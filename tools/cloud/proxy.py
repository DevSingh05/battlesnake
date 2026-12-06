#!/usr/bin/env python3
"""Front door on the cloud VM (port 7400).

Every arena request goes to two backends at once:
  home  = the laptop's server through a reverse SSH tunnel (127.0.0.1:7402), full strength
  local = the snake running on this VM (127.0.0.1:7401), always on
The home answer is used if it arrives before HOME_DEADLINE seconds; otherwise the local answer.
So the snake stays online when the laptop sleeps and plays at laptop strength when it is awake.
"""
import asyncio, time, sys

HOME = ("10.0.0.250", 7400)  # ARM machine, private address
LOCAL = ("127.0.0.1", 7401)
HOME_DEADLINE = 0.47
stats = {"home": 0, "local": 0, "fail": 0}


async def call(addr, raw, timeout):
    r, w = await asyncio.wait_for(asyncio.open_connection(*addr), 0.15)
    try:
        w.write(raw)
        await w.drain()
        head = await asyncio.wait_for(r.readuntil(b"\r\n\r\n"), timeout)
        n = 0
        for line in head.split(b"\r\n"):
            if line.lower().startswith(b"content-length:"):
                n = int(line.split(b":")[1])
        body = await asyncio.wait_for(r.readexactly(n), timeout) if n else b""
        status = head.split(b"\r\n")[0].split(b" ")[1]
        if status != b"200":
            raise RuntimeError("status %r" % status)
        return body
    finally:
        w.close()


async def handle(reader, writer):
    try:
        while True:
            head = await reader.readuntil(b"\r\n\r\n")
            t0 = time.monotonic()
            lines = head.split(b"\r\n")
            method, path = lines[0].split(b" ")[:2]
            n = 0
            for line in lines[1:]:
                if line.lower().startswith(b"content-length:"):
                    n = int(line.split(b":")[1])
            body = await reader.readexactly(n) if n else b""
            raw = (method + b" " + path + b" HTTP/1.1\r\nHost: snake\r\nContent-Type: application/json\r\n"
                   b"Connection: close\r\nContent-Length: " + str(len(body)).encode() + b"\r\n\r\n" + body)
            local = asyncio.ensure_future(call(LOCAL, raw, 2.0))
            out, src = None, "local"
            if path.startswith(b"/move"):
                home = asyncio.ensure_future(call(HOME, raw, 1.0))
                try:
                    out = await asyncio.wait_for(asyncio.shield(home), HOME_DEADLINE - (time.monotonic() - t0))
                    src = "home"
                except Exception:
                    home.cancel()
            elif path != b"/":
                asyncio.ensure_future(call(HOME, raw, 1.0)).add_done_callback(lambda f: f.exception())
            if out is None:
                try:
                    out = await local
                except Exception:
                    out, src = b'{"move":"up"}', "fail"
            else:
                local.add_done_callback(lambda f: f.cancelled() or f.exception())
            if path.startswith(b"/move"):
                stats[src] += 1
                if sum(stats.values()) % 200 == 0:
                    print(time.strftime("%F %T"), stats, flush=True)
            writer.write(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: "
                         + str(len(out)).encode() + b"\r\n\r\n" + out)
            await writer.drain()
    except (asyncio.IncompleteReadError, ConnectionError, asyncio.LimitOverrunError):
        pass
    finally:
        writer.close()


async def main():
    srv = await asyncio.start_server(handle, "0.0.0.0", 7400)
    async with srv:
        await srv.serve_forever()

asyncio.run(main())
