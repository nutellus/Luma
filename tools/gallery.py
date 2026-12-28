"""Build the offline comparison page with only the Python standard library."""
from pathlib import Path
import argparse
import base64
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("output", type=Path)
parser.add_argument("--images", type=Path, default=Path(__file__).resolve().parents[1] / "previews")
args = parser.parse_args()
here = args.images

out = args.output
def data(p):
 return 'data:image/png;base64,'+base64.b64encode(p.read_bytes()).decode('ascii')
def pair(name,title,memo,labels,images,default=1):
 return (f'<section><h2>{title}</h2><p>{memo}</p><fieldset><legend>{title}</legend>'+
 ''.join(f'<input type="radio" name="{name}" id="{name}{i}" class="r{i}" {"checked" if i==default else ""}><label for="{name}{i}">{l}</label>' for i,l in enumerate(labels))+
 '<div class="frame">'+''.join(f'<img class="i{i}" src="{data(pic)}" alt="{title}, {label}">' for i,(pic,label) in enumerate(zip(images,labels)))+'</div></fieldset></section>')
html="""<!doctype html>
<html lang="ru"><head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>Luma 1.2 · Новые возможности</title>
<style>
html{scroll-behavior:smooth}
*{box-sizing:border-box}
:root{color-scheme:dark;font:16px/1.5 system-ui,'Segoe UI',sans-serif;color:#f4f5ff;background:#0e1016}
body{margin:auto;max-width:1536px;padding:clamp(16px,4vw,48px)}
header{display:flex;align-items:center;gap:12px;padding:0 0 18px;font-size:18px;font-weight:650}
.logo{display:grid;grid-template-columns:repeat(2,11px);gap:2px;transform:rotate(-5deg)}
i{display:block;height:11px;background:#a0baff;border-radius:4px}i:nth-child(2),i:nth-child(3){background:#6b86fa}
small{font-size:13px;font-weight:450;color:#b9c9ff;background:#20283c;border-radius:8px;padding:4px 9px}
section{padding:30px 0;border-top:1px solid #2c303a}
h2{font-size:clamp(22px,3vw,32px);font-weight:620;letter-spacing:-.03em;line-height:1.13;margin:0}
p,footer{max-width:84ch;color:#b3bace;margin:10px 0 19px;text-wrap:pretty}
fieldset{border:0;min-width:0;margin:0;padding:0}
legend,input{position:absolute;height:1px;width:1px;overflow:hidden;white-space:nowrap;clip-path:inset(50%);pointer-events:none}
label{cursor:pointer;display:inline-flex;padding:7px 15px;border-radius:24px;color:#d0d5e0;background:#242833;font:500 14px/1.6 system-ui,sans-serif;margin:0 6px 6px 0}
input:checked+label{background:#cedbff;color:#152653}
input:focus-visible+label{outline:2px solid #7d9cef;outline-offset:3px}
section:has(#options0) .frame img{max-width:960px;margin:auto;min-width:0}section:has(#options0) .frame{background:transparent}label:hover{box-shadow:inset 0 0 0 1px #8792a6}
.frame{margin-top:12px;overflow:auto;border-radius:15px;background:#141720}
.frame img{width:100%;height:auto;min-width:840px;display:none}
.r0:checked~.frame .i0,.r1:checked~.frame .i1,.r2:checked~.frame .i2,.r3:checked~.frame .i3,.r4:checked~.frame .i4,.r5:checked~.frame .i5,.r6:checked~.frame .i6{display:block}
#start0~.frame img{max-width:760px;margin:auto;min-width:0}
#start0~.frame{background:transparent}
#switch0~.frame img{min-width:0;max-width:1050px;margin:auto}
#switch0~.frame{background:transparent}
#start0~.frame img,#switch0~.frame img{border-radius:14px}
footer{font-size:14px;margin-top:0}
@media(max-width:680px){label{padding:7px 12px;font-size:13px}section{padding:22px 0}.frame img{min-width:0}.frame{border-radius:8px}section:has(#material0,#form0,#dock0,#cycle0) .frame img{min-width:1000px}}
#schedule0~.frame img,#tiles0~.frame img{margin:auto;min-width:0;max-width:960px}#tiles0~.frame img{max-width:464px}
#schedule0~.frame,#tiles0~.frame{background:transparent}
#schedule0~.frame img,#tiles0~.frame img{border-radius:14px}
section:has(#schedule0){background:linear-gradient(140deg,#17203b,#1a1328 58%,#131520);margin:0 0 34px;border:1px solid #343454;border-radius:26px;padding:clamp(10px,2.4vw,36px)}
section:has(#schedule0) h2{padding-top:6px}
@media(min-width:1040px){
  section:has(#schedule0){display:grid;grid-template-columns: minmax(290px,0.82fr) minmax(480px,1.42fr);gap:12px 30px;align-items:center;grid-template-rows:minmax(0,1fr) repeat(4,auto) minmax(0,1fr)}
  section:has(#schedule0) fieldset{display:contents}
  section:has(#schedule0) h2{grid-area:1/1;align-self:end;font-size:clamp(32px,3vw,54px);max-width:12ch}
  section:has(#schedule0) p{grid-area:2/1;align-self:start;margin:5px 0}
  section:has(#schedule0) .frame{grid-area:1/2/7/3;margin:0}
  section:has(#schedule0) label:last-of-type{align-self:start}section:has(#schedule0) label{justify-self:start;margin:0;padding:7px 15px}
}
@media(prefers-reduced-motion:reduce){html{scroll-behavior:auto}}
</style></head>
<body><header><span class="logo" aria-hidden="true"><i></i><i></i><i></i><i></i></span>Luma 1.2 <small>Windows 11</small></header><p>Нажимайте на названия, чтобы сравнить варианты. На телефоне проведите по длинной панели в сторону, чтобы рассмотреть детали.</p>"""

def group(key,title,text,labels,pics,index=0):
 return pair(key,title,text,labels,[here/(p+'.png') for p in pics],index)
html+=group('schedule','День и ночь','Автоматическая смена темы по местному времени. Цвет и тонировку стекла можно настроить отдельно для каждого режима.', ['День','Ночь','Временная тема','Компактный вид'],['1.2/day','1.2/night','1.2/temporary','1.2/flip-compact'],1)
html+=group('cycle','Один док в разное время','Светлая тема с 08:00, тёмная с 20:00. На панели показаны тестовые данные.', ['10:27','22:22'],['1.2/day-dock','1.2/night-dock'])
html+=group('tiles','Быстрые настройки','Кнопка с кистью показывает время ближайшей смены темы. Нажмите ещё раз, чтобы вернуться к расписанию.', ['По расписанию','Вручную'],['1.2/quick-day','1.2/quick-override'])
html+=group('form','Форма панели','Один материал «Кристалл» на одном фоне. «Док» объединяет виджеты на общей поверхности, «Плитки» выделяют каждую группу.', ['Док','Единая','Плитки','Капсулы'],['bar-dock-crystal','bar-crystal','bar-tiles-crystal','bar-capsules-crystal'])
html+=group('material','Материал','У каждого пресета свои глубина, блики, тонировка, насыщенность и размытие. Для сравнения освещения во всех кадрах выбран «Док».',['Кристалл','Жемчуг','Дымка','Призма','Жемчуг · светлая','Призма · светлая'],['bar-dock-'+s for s in ['crystal','pearl','smoke','prism','pearl-light','prism-light']],3)
html+=group('dock','Наведение и виджеты','Справа видны кнопки рабочего стола и корзины. Сравните размеры соседних значков при наведении. На телефоне прокрутите к правому краю.',['В покое','При наведении'],['bar-dock-crystal-tools-bin','bar-dock-crystal-tools-bin-hover=150'],1)
html+=group('chat','Цвет под окнами','У свободной полосы можно задать два цвета. При смене направления поле ввода остаётся на месте.', ['Два цвета','В обратную сторону','Без градиента','Светлая тема'],['chat-strip=violet-duo-dock-tools','chat-strip=violet-duo-dock-reverse-tools','chat-strip=plain-dock-tools','chat-strip=amber-duo-tiles-light-tools'])
html+=group('start','Закрепления в «Пуске»','Перетащите приложение на другую плитку. Отпустите для сохранения или нажмите Esc для отмены.',['До переноса','Проводник на четвёртом месте','Все приложения'],['start','start-drag','start-all'],1)
html+=group('options','Настройки','Сохранить оформление и загрузить его на другом компьютере можно в разделе «Внешний вид».',['Панель','Стекло','Два цвета','Компактный вид','Внешний вид'],['settings-bar-dock','settings-glass-prism','settings-glass-strip=violet-duo','settings-glass-prism-compact','settings-look'],1)
html+='<footer>Кадры встроенного рендерера Luma 1.2 с тестовыми данными. Фон и преломление имитируют композицию Windows. Файл работает без сети.</footer></body></html>'
out.write_text(html,encoding="utf-8")
print(out, out.stat().st_size)
