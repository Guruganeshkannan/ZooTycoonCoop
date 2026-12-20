"""Pair two private Zoo Tycoon connections, leaving their game frames untouched."""
import asyncio
import contextlib
import struct
import re
import os
import sys
import threading

waiting={}
MAX_ROOMS=16

async def forward(reader,writer):
    while True:
        block=await asyncio.wait_for(reader.read(65536),45)
        if not block:return
        writer.write(block)
        await asyncio.wait_for(writer.drain(),20)

async def handle(reader,writer):
    try:
        async with asyncio.timeout(6):
            n=struct.unpack('>I',await reader.readexactly(4))[0]
            if n!=13:return
            header=await reader.readexactly(n)
        if not re.fullmatch(rb'(HOST|JOIN) [0-9]{8}',header):return
        role,code=header.split()
        if role==b'HOST':
            if code in waiting or len(waiting)>=MAX_ROOMS:return
            ready=asyncio.get_running_loop().create_future()
            waiting[code]=(reader,writer,ready)
            try:
                async with asyncio.timeout(175):
                    while not ready.done() and not reader.at_eof():
                        await asyncio.sleep(.2)
                if ready.done():await ready.result()
            finally:
                if code in waiting and waiting[code][2] is ready:waiting.pop(code)
        else:
            room=waiting.pop(code,None)
            if not room:return
            src,dst,ready=room
            if ready.done() or src.at_eof():return
            done=asyncio.get_running_loop().create_future()
            ready.set_result(done)
            tasks=[asyncio.create_task(forward(reader,dst)),asyncio.create_task(forward(src,writer))]
            try:
                await asyncio.wait(tasks,return_when=asyncio.FIRST_COMPLETED)
            finally:
                for task in tasks:task.cancel()
                await asyncio.gather(*tasks,return_exceptions=True)
                if not done.done():done.set_result(None)
    except (OSError,asyncio.IncompleteReadError,TimeoutError):pass
    finally:
        writer.close()
        with contextlib.suppress(OSError):await writer.wait_closed()

async def serve():
    async with await asyncio.start_server(handle,'0.0.0.0',28743) as srv:
        print('Zoo Tycoon private relay listening on TCP 28743. Ctrl+C stops it.',flush=True)
        await srv.serve_forever()
if __name__=='__main__':
    if '--game-managed' in sys.argv:
        def watch_game():
            sys.stdin.buffer.read(1)
            os._exit(0)
        threading.Thread(target=watch_game, daemon=True).start()
    try:asyncio.run(serve())
    except KeyboardInterrupt:pass
