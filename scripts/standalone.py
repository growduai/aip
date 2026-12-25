"""Build a private macOS arm64 offline install from the current Python and Homebrew."""
import importlib
import importlib.metadata as metadata
import os
from pathlib import Path
import platform
import shutil
import subprocess as sp
import sys
import sysconfig

if (sys.platform,platform.machine()) != ('darwin','arm64'):
    raise SystemExit('macOS arm64 required')
root=Path(sys.argv[2]).absolute()
root.mkdir()
bin=root/'bin'
bin.mkdir()
lib=root/'lib'
lib.mkdir()
licenses=root/'licenses'
licenses.mkdir()
stdlib=Path(sysconfig.get_path('stdlib'))
dest=lib/stdlib.name
ignore=shutil.ignore_patterns('__pycache__','config-*-darwin','tests','test','*.pyc','site-packages','idlelib','ensurepip','tkinter','turtledemo')
shutil.copytree(stdlib,dest,ignore=ignore)
for module,dist in [('PIL','pillow'),('numpy','numpy'),('scipy','scipy'),('fontTools','fonttools'),('cairo','pycairo')]:
    source=Path(importlib.import_module(module).__file__).parent
    shutil.copytree(source,dest/'site-packages'/module,ignore=ignore)
    d=metadata.distribution(dist)
    for f in d.files or []:
        if '.dist-info/' in str(f) and ('license' in str(f).lower() or f.name=='METADATA'):
            target=dest/'site-packages'/f
            target.parent.mkdir(exist_ok=True,parents=True)
            shutil.copyfile(d.locate_file(f),target)
shutil.copyfile(sys.argv[1],bin/'aip-core')
for name in ('python3','ffmpeg','ffprobe'):
    shutil.copyfile(stdlib.parent.parent/'Resources/Python.app/Contents/MacOS/Python' if name=='python3' else shutil.which(name),bin/name)
for p in bin.iterdir():
    p.chmod(0o755)

def patch(p):
    args=[]
    lines=sp.check_output(['otool','-arch','arm64','-L',p],text=True).splitlines()
    for line in lines[1:]:
        dep=line.strip().split(' (compatibility')[0]
        if p.suffix=='.dylib' and line==lines[1] and Path(dep).name==p.name:
            args+=['-id','@loader_path/'+p.name]
            continue
        if dep.startswith(('/usr/lib/','/System/Library/')):
            continue
        if dep.startswith('@loader_path/'):
            assert (p.parent/dep[13:]).is_file(), dep
            continue
        if not dep.startswith('/opt/homebrew/'):
            raise ValueError((p,dep))
        src=Path(dep).resolve(strict=True)
        target=lib/Path(dep).name
        if p==target:
            args+=['-id','@loader_path/'+p.name]
            continue
        if target not in copied:
            copied[target]=src
            shutil.copyfile(src,target)
            target.chmod(0o755)
            patch(target)
        elif copied[target]!=src:
            raise ValueError((src,copied[target]))
        args+=['-change',dep,'@loader_path/'+os.path.relpath(target,p.parent)]
    if args:
        sp.run(['install_name_tool',*args,p],check=True)
        sp.run(['codesign','--force','--sign','-',p],check=True)
copied={}
for p in [*bin.iterdir(),*dest.rglob('*.so'),*dest.rglob('*.dylib')]:
    patch(p)
for src in set(copied.values()):
    package=Path(*src.parts[:6])
    for f in package.iterdir():
        if f.is_file() and f.name.upper().startswith(('COPYING','LICENSE','NOTICE')):
            shutil.copyfile(f,licenses/(package.parent.name+'-'+f.name))
repo=Path(__file__).resolve().parents[1]
for doc in ['studio.md','portrait.md','workshop.md','standalone.md']:
    shutil.copyfile(repo/'docs'/doc,root/doc)
for name,target in [('launcher.sh',bin/'aip'),('install.command',root/'install.command')]:
    shutil.copyfile(repo/'scripts'/name,target)
    target.chmod(0o755)
print(root,len(copied),'shared libraries')
