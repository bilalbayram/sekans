"""Run with python3 make.py. See README for requirements."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess as sp
import tempfile
import sys

sys.dont_write_bytecode=True
from art import atlas
from scene import frame

here=Path(__file__).resolve().parent
parser=argparse.ArgumentParser()
parser.add_argument('--width',type=int,default=1080)
parser.add_argument('--samples',type=int,default=4,choices=[1,2,4,8])
parser.add_argument('--fps',type=int,default=60)
parser.add_argument('--start',type=float,default=0)
parser.add_argument('--end',type=float,default=21)
parser.add_argument('--stills',type=float,nargs='+')
parser.add_argument('--out',type=Path,default=here.parents[1]/'docs/media/sekans.mp4')
opts=parser.parse_args()
width=opts.width
height=width*5//4
assert width%8==0 and 0<=opts.start<opts.end<=21
with tempfile.TemporaryDirectory() as tmp:
    exe=Path(tmp)/'render'
    sp.run(['clang++','-O3','-std=c++17','-fobjc-arc','-framework','Metal','-framework','Foundation',here/'render.mm','-o',exe],check=True)
    with tempfile.TemporaryFile() as inp:
        inp.write(atlas.tobytes())
        times=opts.stills or [i/opts.fps for i in range(round(opts.start*opts.fps),round(opts.end*opts.fps))]
        for t in times:
            inp.write(frame(t))
        inp.seek(0)
        cmd=[exe,here/'studio.metal',str(width),str(opts.samples)]
        if opts.stills:
            from PIL import Image
            with sp.Popen(cmd,stdin=inp,stdout=sp.PIPE) as p:
                for t in times:
                    im=Image.frombytes('RGBA',(width,height),p.stdout.read(width*height*4))
                    im.save(opts.out/f'{t:.2f}.png')
                assert p.wait()==0
        else:
            from music import score
            wav=Path(tmp)/'score.wav'
            score(wav)
            ffmpeg=os.getenv('FFMPEG') or shutil.which('ffmpeg')
            if not ffmpeg:
                import imageio_ffmpeg
                ffmpeg=imageio_ffmpeg.get_ffmpeg_exe()
            with sp.Popen(cmd,stdin=inp,stdout=sp.PIPE) as p:
                sp.run([ffmpeg,'-loglevel','error','-stats','-y','-f','rawvideo','-pix_fmt','rgba','-s',f'{width}x{height}',
                        '-r',str(opts.fps),'-i','-','-ss',str(opts.start),'-t',str(opts.end-opts.start),'-i',wav,
                        '-c:v','libx264','-preset','fast','-crf','16','-pix_fmt','yuv420p','-c:a','aac','-b:a','192k',
                        '-movflags','+faststart',opts.out],stdin=p.stdout,check=True)
                assert p.wait()==0

