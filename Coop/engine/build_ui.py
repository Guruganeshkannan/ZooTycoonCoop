from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED
import argparse
import re
from io import BytesIO
from PIL import Image, ImageDraw
def startup_layout(original):
    layout = original.decode("ascii").replace(chr(13), "")
    template = layout.split("[Exit]")[1].split("[Version_Label]")[0].strip()
    rows = []
    for name, key, x in [("CoopCreate", 29481, 138), ("CoopJoin", 29482, 406)]:
        row = template
        for field, value in dict(id=key, textid=key, helpid=key+2, x=x, y=548, dx=256).items():
            row, count = re.subn(r"^" + field + r"\s*=.*$", f"{field} = {value}", row, flags=re.M)
            if count != 1:
                raise ValueError(f"Unsupported startup layout field: {field}")
        rows.append(f"[{name}]\n{row}\nstate = 2048")
    return original + b"\r\n" + crlf("\n\n".join(rows))

# Reference the player's own installed art and font IDs.
def control(key,x,y,w,kind='UIText',style='',align='center'):
    return f"""
[Coop{key}]
type={kind}
id={key}
x={x}
y={y}
dx={w}
dy=fitfont
justify={align}
font=14000
fontsize=14001
border=3
forecolor={37 if kind=='UIText' and key!=29502 else 255}
forecolor={65 if kind=='UIText' and key!=29502 else 222}
forecolor={44 if kind=='UIText' and key!=29502 else 115}
shadowtext={int(kind!='UIText' or key==29502)}
highlightcolor=255
highlightcolor=255
highlightcolor=192
selectcolor=140
selectcolor=255
selectcolor=235
backcolor=48
backcolor=70
backcolor=43
transparent={int(kind=='UIText')}
layer=3
{style}
"""
def button(key,x,y,w):
    return control(key,x,y,w,'UIButton','state=2048\nanimation=ui/gameopts/textbck/textbck')
panel="""[LayoutInfo]
x=center
y=center
dx=500
dy=300
id=29500
layer=8
state=1

[Background]
type=UIImage
id=29501
x=0
y=0
animation=ui/tutorial/tutorial/tutorial
layer=0
"""
panel+=control(29502,53,2,394)
panel+=control(29503,15,41,160,align='left')
panel+=control(29504,179,41,300,'UIEditableText',align='left')
panel+=control(29505,15,82,160,align='left')
panel+=control(29506,179,82,300,'UIEditableText',align='left')
panel+=control(29507,12,130,476)
panel+=control(29508,12,163,476)
panel+=button(29509,25,206,130)+button(29510,185,206,130)+button(29511,345,206,130)
panel+=control(29512,10,252,480)
panel+=button(29513,346,39,130).replace('state=2048','state=2049').replace('layer=3','layer=4')
panel=panel.replace('id=29504\nx=179\ny=41\ndx=300','id=29504\nx=179\ny=41\ndx=162')
panel+=button(29514,80,123,140)
panel+=button(29515,275,123,145)
panel+=button(29516,175,173,150).replace("state=2048","state=2049")
panel+=button(29517,175,111,150).replace("state=2048","state=2049")
panel+=control(29518,12,155,476,style="state=1")
panel+=control(29519,12,180,476,style="state=1")
for index in range(5):
    panel+=control(29531+index,25,33+index*33,450,'UIButton','state=2048'+chr(10)+'animation=ui/gameopts/textbck/textbck')
def chat_icon():
    scale=4
    icon=Image.new('RGBA',(28*scale,24*scale))
    draw=ImageDraw.Draw(icon)
    draw.polygon([(6*scale,14*scale),(6*scale,22*scale),(15*scale,14*scale)],
                 fill='#e9c875')
    draw.rounded_rectangle((scale,scale,27*scale,17*scale),radius=5*scale,
                           fill='#304e36',outline='#e9c875',width=2*scale)
    for x in (8,14,20):
        draw.ellipse(((x-1)*scale,7*scale,(x+1)*scale,9*scale),fill='#fff2b5')
    data=BytesIO()
    icon.resize((28,24),Image.Resampling.LANCZOS).save(data,format='TGA')
    return data.getvalue()

def crlf(val):return val.strip().replace('\n','\r\n').encode('ascii')+b'\r\n'
def build_layout(game, out):
    (out / "dlupdate").mkdir(parents=True, exist_ok=True)
    with ZipFile(game/'ZUPDATE1/ui4.ztd') as z,ZipFile(out/'dlupdate/coopmenu.ztd','w',compression=ZIP_DEFLATED) as dest:
        dest.writestr('ui/startup.lyt',startup_layout(z.read('ui/startup.lyt')))
        src=z.read('ui/gamescrn.lyt')
        src+=b'\r\n[CoopRoom]\r\ntype=UILayout\r\nlayout=ui/coop.lyt\r\nstate=1\r\n'
        src+=b'\r\n'+crlf(control(29520,'right',4,210,'UIButton','state=2049\ntextid=29481').replace('layer=3','layer=6'))
        src+=b'\r\n'+crlf(control(29521,'right',30,150,'UIButton','state=2049\nanimation=ui/gameopts/textbck/textbck').replace('layer=3','layer=6'))
        src+=b'\r\n'+crlf('''
    [CoopChatIcon]
    type=UIImage
    id=29522
    anchor=29521
    x=4
    y=0
    dx=28
    dy=24
    normal=ui/coop-chat.tga
    transparent=1
    layer=7
    state=1
    ''')
        dest.writestr('ui/coop-chat.tga',chat_icon())
        dest.writestr('ui/gamescrn.lyt',src)
        dest.writestr('ui/coop.lyt',crlf(panel))

if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("game", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    build_layout(args.game, args.out)
