import asyncio,struct
from relay import handle,waiting
async def verify():
    async with await asyncio.start_server(handle,'127.0.0.1',0) as s:
        async def peer(role):
            r,w=await asyncio.open_connection('127.0.0.1',s.sockets[0].getsockname()[1])
            w.write(struct.pack('>I',13)+role)
            await w.drain()
            return r,w
        ar,aw=await peer(b'HOST 12345678')
        await asyncio.sleep(.05)
        br,bw=await peer(b'JOIN 11111111')
        assert not await br.read(1)
        cr,cw=await peer(b'JOIN 12345678')
        cw.write(b'guest')
        assert await ar.readexactly(5)==b'guest'
        aw.write(b'zoo'*500000)
        assert await cr.readexactly(1500000)==b'zoo'*500000
        cw.close()
        assert not await ar.read(1)
        assert not waiting
        aw.close()
        bw.close()
        print('Relay matched, rejected wrong PIN, forwarded both ways, released room')
asyncio.run(asyncio.wait_for(verify(),4))
