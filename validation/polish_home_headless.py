"""Headless local-page checks via --dump-dom, without a remote debugging port."""
from pathlib import Path
import shutil,subprocess,time,re,html,json
P=Path(__file__).resolve().parents[1]
out=P/'reports/polish-0.14.0';out.mkdir(parents=True,exist_ok=True)
work=P/'work'/('polish-dom-'+str(time.time_ns()));assets=work/'assets';shutil.copytree(P/'assets',assets)
f=assets/'home.html';s=f.read_text(encoding='utf-8').replace('</head>','<script src="polish-check.js" defer></script></head>');f.write_text(s,encoding='utf-8')
shutil.copy2(P/'validation/fixtures/polish-check.js',assets/'polish-check.js')
args=[r'C:\Program Files\Google\Chrome\Application\chrome.exe','--headless=new','--no-first-run','--no-default-browser-check','--disable-background-networking','--user-data-dir='+str(work/'profile'),'--window-size=1280,800','--virtual-time-budget=3000','--dump-dom','--screenshot='+str(out/'headless-camp.png'),f.as_uri()]
r=subprocess.run(args,capture_output=True,timeout=45,creationflags=subprocess.CREATE_NO_WINDOW);(out/'headless-dom.log').write_bytes(r.stderr)
dom=r.stdout.decode('utf-8','replace');m=re.search(r'<pre id="polish-results"[^>]*>(.*?)</pre>',dom,re.S);assert m,'Result element missing'
checks=json.loads(html.unescape(m[1]));(out/'headless-dom-checks.json').write_text(json.dumps({'scope':'Local Chromium page only; no native CEF Views coverage','checks':checks},indent=2),encoding='utf-8');print(json.dumps(checks));assert all(checks.values())
