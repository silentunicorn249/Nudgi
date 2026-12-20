from pathlib import Path
import html, tempfile, subprocess, re, json, time, base64, os, sys
from urllib.request import urlopen
import websocket

root=Path.cwd()
out=root/'assets'/'nudgi'
out.mkdir(parents=True, exist_ok=True)
base=(root/'dist'/'index.html').read_text(encoding='utf-8')
js=next((root/'dist'/'assets').glob('index-*.js')).read_text(encoding='utf-8')
css=next((root/'dist'/'assets').glob('index-*.css')).read_text(encoding='utf-8')
base=re.sub(r'<script.*?</script>|<link rel="stylesheet".*?>','',base,flags=re.S)
base=base.replace('</head>', '<style>'+css+'</style></head>')
settings=dict(workMinutes=25,breakMinutes=5,workInactivityMinutes=5,continuousActivitySeconds=30,activityPauseSeconds=10,beforeBreakExtensionMinutes=5,duringBreakExtensionMinutes=5,autostart=False)

def make_state(theme, phase='working', prompt=None, paused=False):
    seconds=1080 if phase=='working' else 216
    if paused: seconds=900 if phase=='working' else 180
    return dict(settings=settings,appearance=theme,phase=phase,prompt=prompt,promptId=1,timerId=1,
                secondsRemaining=seconds,durationSeconds=1500 if phase=='working' else 300,
                paused=paused,awaitingReturn=prompt=='breakComplete',idleAvailable=True,locked=False,
                startupIssue=None,revision=1)

def document(theme, state, reminder=False):
    label='reminder' if reminder else 'main'
    state_json=json.dumps(state,separators=(',',':'))
    mock=f'''window.isTauri=true;window.__TAURI_INTERNALS__={{metadata:{{currentWindow:{{label:"{label}"}}}},transformCallback:()=>1,invoke:async cmd=>cmd==="status"?{state_json}:1}};'''
    return base.replace('</body>', '<script>'+mock+'</script><script type="module">'+js+'</script></body>')

items=[]
for theme in ('dark',):
    for phase,name in [('working','focus'),('snoozed','extra-work'),('break','break')]:
        items.append((f'{theme}-main-{name}',theme,make_state(theme,phase),False,''))
    items.append((f'{theme}-main-paused',theme,make_state(theme,'working',paused=True),False,''))
    items.append((f'{theme}-main-editing',theme,make_state(theme),False,'edit'))
    items.append((f'{theme}-main-settings',theme,make_state(theme),False,'settings'))
    for prompt in ('away','takeBreak','breakActivity','breakComplete','resumePaused'):
        items.append((f'{theme}-reminder-{prompt}',theme,make_state(theme,'break' if prompt in ('breakActivity','breakComplete','resumePaused') else 'working',prompt),True,''))

for filename,theme,state,reminder,mode in items:
    doc=document(theme,state,reminder)
    w,h=(400,248 if state['prompt']=='takeBreak' else 236 if state['prompt']=='breakActivity' else 148 if state['prompt']=='breakComplete' else 208 if state['prompt']=='resumePaused' else 192) if reminder else (520,760 if mode=='settings' else 560)
    board=f'''<!doctype html><meta charset="utf-8"><style>html,body{{margin:0;width:{w}px;height:{h}px;overflow:hidden;background:{'#d8e1d9' if theme=='light' else '#0c1512'}}}iframe{{display:block;border:0;width:{w}px;height:{h}px}}</style><iframe srcdoc="{html.escape(doc,quote=True)}"></iframe>'''
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        page=Path(tmp)/'preview.html'; page.write_text(board,encoding='utf-8')
        profile=Path(tmp)/'profile'
        proc=subprocess.Popen([r'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe','--headless=new','--no-first-run','--disable-gpu','--remote-debugging-port=0','--user-data-dir='+str(profile),page.as_uri()],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            target=None
            for _ in range(240):
                try:
                    port=(profile/'DevToolsActivePort').read_text().splitlines()[0]
                    targets=json.load(urlopen(f'http://127.0.0.1:{port}/json/list'))
                    target=next(t for t in targets if 'preview.html' in t['url'])
                    break
                except Exception: time.sleep(.1)
            if target is None: raise RuntimeError('Edge CDP target unavailable')
            ws=websocket.create_connection(target['webSocketDebuggerUrl'],suppress_origin=True,timeout=20)
            counter=0
            def call(method, **params):
                nonlocal_counter[0]+=1
                ws.send(json.dumps({'id':nonlocal_counter[0],'method':method,'params':params}))
                while True:
                    result=json.loads(ws.recv())
                    if result.get('id')==nonlocal_counter[0]: return result.get('result',{})
            nonlocal_counter=[0]
            call('Emulation.setDeviceMetricsOverride',width=w,height=h,deviceScaleFactor=1.5,mobile=False)
            time.sleep(.8)
            if mode=='settings':
                call('Runtime.evaluate',expression="document.querySelector('iframe').contentDocument.querySelector('details.settings').open=true")
            elif mode=='edit':
                call('Runtime.evaluate',expression="document.querySelector('iframe').contentDocument.querySelector('#countdown').click()")
            time.sleep(.3)
            data=call('Page.captureScreenshot',format='png')['data']
            (out/f'{filename}.png').write_bytes(base64.b64decode(data))
            ws.close()
        finally:
            subprocess.run(['taskkill','/PID',str(proc.pid),'/T','/F'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try: proc.wait(timeout=4)
            except subprocess.TimeoutExpired: proc.kill()
print(f'captured {len(items)} screenshots in {out}')

