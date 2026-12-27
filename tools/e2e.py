"""本物のコンソールを開き、キーを送って画面を読み取る通し試験(Windows 専用)。

    python tools/e2e.py target/release/steel-ignition.exe [結果.txt]

窓は隠して開く。記録は一時ファイルに置き、利用者の記録には触れない。1つでも失敗すれば終了コード 1。
"""
import sys; sys.stdout.reconfigure(encoding='utf-8')
import ctypes as C, ctypes.wintypes as W, subprocess, time, os, tempfile
EXE = os.path.abspath(sys.argv[1])
if len(sys.argv) < 4:
    OUT = os.path.abspath(sys.argv[2]) if len(sys.argv) > 2 else os.path.join(tempfile.mkdtemp(prefix='si-e2e-'), 'result.txt')
    if os.path.exists(OUT): os.remove(OUT)
    si = subprocess.STARTUPINFO(); si.dwFlags = 1; si.wShowWindow = 0
    p = subprocess.Popen([sys.executable, __file__, EXE, OUT, 'child'], creationflags=0x10, startupinfo=si)
    try: p.wait(240)
    except subprocess.TimeoutExpired: p.kill(); sys.exit('時間切れ')
    t = open(OUT, encoding='utf-8').read(); print(t)
    n = [sum(l.startswith(w) for l in t.splitlines()) for w in ('PASS', 'FAIL')]
    print(f'\n合格 {n[0]}  失敗 {n[1]}'); sys.exit(n[1] > 0 or n[0] < 40)
OUT = sys.argv[2]
k = C.WinDLL('kernel32', use_last_error=True)
class COORD(C.Structure): _fields_ = [('X', C.c_short), ('Y', C.c_short)]
class RECT(C.Structure): _fields_ = [(n, C.c_short) for n in 'LTRB']
class INFO(C.Structure): _fields_ = [('size', COORD), ('cur', COORD), ('attr', W.WORD), ('win', RECT), ('max', COORD)]
class FONT(C.Structure): _fields_ = [('cb', W.ULONG), ('n', W.DWORD), ('sz', COORD), ('fam', W.UINT), ('wt', W.UINT), ('face', C.c_wchar * 32)]
class KEY(C.Structure): _fields_ = [('down', W.BOOL), ('rep', W.WORD), ('vk', W.WORD), ('sc', W.WORD), ('ch', C.c_wchar), ('st', W.DWORD)]
class REC(C.Structure): _fields_ = [('type', W.WORD), ('key', KEY)]
k.CreateFileW.restype = W.HANDLE
o = W.HANDLE(k.CreateFileW('CONOUT$', 0xC0000000, 3, None, 3, 0, None)); i = W.HANDLE(k.CreateFileW('CONIN$', 0xC0000000, 3, None, 3, 0, None))
log = []
f = FONT(); f.cb = C.sizeof(f); f.sz = COORD(3, 6); f.fam = 54; f.wt = 400; f.face = 'Consolas'; k.SetCurrentConsoleFontEx(o, False, C.byref(f))
k.SetConsoleScreenBufferSize(o, COORD(280, 72)); k.SetConsoleWindowInfo(o, True, C.byref(RECT(0, 0, 279, 71)))
n = INFO(); k.GetConsoleScreenBufferInfo(o, C.byref(n)); log.append(f'console window {n.win.R - n.win.L + 1}x{n.win.B - n.win.T + 1}')
SV = OUT + '.save'
if os.path.exists(SV): os.remove(SV)

def mode(q):
    m = W.DWORD(); k.GetConsoleMode(q, C.byref(m)); return m.value
def visible():
    c = (W.DWORD * 2)(); k.GetConsoleCursorInfo(o, c); return bool(c[1])
def start(): return subprocess.Popen([EXE], close_fds=False, env=dict(os.environ, STEEL_IGNITION_SAVE=SV))
MODE = mode(i)
p = start()
def h(): return W.HANDLE(k.CreateFileW('CONOUT$', 0xC0000000, 3, None, 3, 0, None))
def screen():
    q = h(); r = []
    for y in range(72):
        b = C.create_unicode_buffer(400); g = W.DWORD(); k.ReadConsoleOutputCharacterW(q, b, 280, COORD(0, y), C.byref(g)); r.append(b[:g.value])
    k.CloseHandle(q); return r
def press(ch, vk=0):
    for d in (True, False):
        r = REC(); r.type = 1; r.key = KEY(d, 1, vk, 0, ch, 0); g = W.DWORD(); k.WriteConsoleInputW(i, C.byref(r), 1, C.byref(g))
    time.sleep(0.05)
def norm(s): return ''.join(s).replace(' ', '').replace('\0', '')
def check(name, *want):
    s = norm(screen()); miss = [w for w in want if w.replace(' ', '') not in s]
    if miss: log.extend('   | ' + l.replace('\0', '')[:150] for l in screen()[:3] + screen()[20:48])
    log.append(('PASS ' if not miss else 'FAIL ') + name + (f'  missing {miss}' if miss else ''))
def ok(name, b): log.append(('PASS ' if b else 'FAIL ') + name)
UP, DOWN, LEFT, RIGHT, F5, F9 = 0x26, 0x28, 0x25, 0x27, 0x74, 0x78
def arrow(vk): press('\0', vk); time.sleep(.08)
def esc(c=''):
    press('\x1b', 27); time.sleep(.2)
    for x in c: press(x); time.sleep(.2)
def goto(name):
    """タイトルのカーソルを name の行へ"""
    for _ in range(16):
        if any('▶' + name.replace(' ', '') in norm(l) for l in screen()): return
        arrow(DOWN)
    ok(f'項目がある: {name}', False)
def enter(): press('\r', 13)
def go(name, *want):
    """出発前の説明を読み、出発する"""
    until(name + 'の説明', 12, 'BRIEFING', 'やること', '最初の一手', '出発'); enter(); until(name, 6, *want)
def until(name, sec, *want):
    e = time.time() + sec
    while time.time() < e and any(w.replace(' ', '') not in norm(screen()) for w in want): time.sleep(.2)
    check(name, *want)
def focus(on):
    """窓の焦点が移った知らせを送る"""
    class FREC(C.Structure): _fields_ = [('type', W.WORD), ('set', W.BOOL), ('pad', C.c_byte * 12)]
    r = FREC(); r.type = 0x10; r.set = on; g = W.DWORD(); k.WriteConsoleInputW(i, C.byref(r), 1, C.byref(g)); time.sleep(.3)
def timer(): return norm(screen()[0]).split('TIME')[-1][:7]
try:
    until('タイトル(OSの言語=日本語)', 8, '操作訓練', 'ランダム任務', 'LANGUAGE', 'HI-SCORE')
    press('l'); until('英語に切替', 2, 'Training', 'Random mission'); press('l'); until('韓国語に切替', 2, '조작 훈련'); press('l'); until('中国語に切替', 2, '操作训练')
    ok('言語の選択を保存', 'lang=zh' in open(SV, encoding='utf-8').read())
    press('l'); until('日本語に戻る', 2, '操作訓練')
    # 訓練
    enter(); until('訓練', 5, '訓練 1/', '歩く')
    press('w'); until('訓練の段が進む', 15, '訓練 2/')
    esc(); check('停止のメニュー', 'PAUSE', '操縦に戻る', 'やり直す', 'タイトルへ', '終了')
    t = norm(screen()); time.sleep(1); ok('停止中は画面が動かない', t == norm(screen()))
    press('m'); until('タイトルへ戻る', 3, 'MENU')
    # 音と設定
    press('m'); time.sleep(.3); check('音を切る', '音 OFF'); ok('音の設定を保存', 'mute=1' in open(SV, encoding='utf-8').read())
    goto('設定'); enter(); until('設定', 3, 'SETUP', '効果音'); esc(); press('m'); time.sleep(.3); check('音を戻す', '音 ON')
    # 敵も期限も無い練習
    goto('フリーライド'); enter(); until('フリーライド', 6, 'FWD SENSOR', '期限なし'); esc('m'); until('練習からタイトルへ', 3, 'MENU')
    # 整備 → 起動 → 出撃
    goto('往復 灰浜第三埠頭'); enter(); until('整備', 4, 'LOADOUT', '全備重量', 'BRIEFING', 'ROUTE')
    until('整備の転倒率が埋まる', 6, '通りの未来'); a = norm(screen()); arrow(RIGHT); time.sleep(1.5); ok('装備で値が変わる', a != norm(screen()))
    enter(); until('起動', 3, 'SELF TEST', '系統の状態'); check('短縮起動', '[Q] 短縮起動'); press('a'); time.sleep(.3); enter(); go('往路', 'FWD SENSOR', '往復')
    esc('m'); until('任務からタイトルへ', 3, 'MENU')
    # 帰り道の操作
    goto('帰り道 灰浜第三埠頭'); enter(); go('帰り道', 'LEG LOAD', 'SYSTEM STATUS', '発見度', 'BALANCE', 'TACTICAL')
    until('先読みが届く', 6, '通り x4'); check('次の一手', '次の一手', '回収船')
    press('i'); time.sleep(.3); check('遮断', 'B系 遮断中')
    press('l'); time.sleep(.3); check('消灯', 'ライト 消'); press('o'); time.sleep(.3); check('電力配分', '脚へ')
    press('j'); time.sleep(.4); check('投棄の一覧', '主砲', '今のまま', 'x0.25'); press('1'); time.sleep(.4); check('主砲を投棄', '捨てた')
    press('b'); until('踏ん張り', 9, '構え踏ん張り')
    press(':'); [press(c) for c in 'rad']; press('\t', 9); enter(); time.sleep(.3); check('コマンド', 'ラジエーター')
    press('あ'); time.sleep(.3); check('日本語入力の検知', '日本語入力がON'); press('p'); time.sleep(.2)
    press('h'); time.sleep(.3); check('操作一覧', '計器の見方', '武器をたたむ', '視線を上げる'); t = timer(); time.sleep(1); ok('操作一覧の間は時計が止まる', t == timer()); press('h')
    t = timer(); time.sleep(1); ok('閉じると時計が進む', t != timer())
    focus(False); check('窓から離れると止まる', 'PAUSE'); focus(True); esc()
    press('\0', F9); time.sleep(3); log.append('計測値 ' + screen()[0].strip()[-75:]); check('端末の計測値', 'fps', 'DRAW'); press('\0', F9)
    esc('r'); time.sleep(.5); check('やり直し', 'TIME 0:0', 'MSN01')
    if 'BRIEFING' in norm(screen()): enter()
    # 倒れて、原因を見て、起きる
    for _ in range(3): press('w')
    for _ in range(80):
        if 'RECOVERY' in norm(screen()): break
        for c in ('d' * 6): press(c)
        time.sleep(.2)
    until('転倒', 20, 'RECOVERY', '起き上がる手順'); press('\0', F5); time.sleep(.5); check('倒れたまま原因を見る', 'WHAT IF', '時間は止まっている')
    press('\0', F5); time.sleep(.3)
    for _ in range(40):
        for c in 'fjjjk ': press(c)
        if 'RECOVERY' not in norm(screen()): break
        time.sleep(.4)
    ok('起立', 'RECOVERY' not in norm(screen()))
    # 退く
    esc('uuu'); check('救難信号は別のキーで確定', '[Enter]', '救難信号を出して退く'); enter(); until('未帰還', 8, 'AFTER ACTION REVIEW', '未帰還:', '救難信号')
    enter(); until('タイトル', 3, 'MENU')
    # 例
    goto('転倒の例'); enter(); until('転倒の例', 20, 'WHAT IF', 'STRIDE', '先読みは転倒の'); enter(); until('タイトル', 3, 'MENU')
    goto('帰還の例'); enter(); until('帰還の例', 20, 'RETURN', 'SCORE', '結果カード'); enter(); until('タイトル', 3, 'MENU')
    ok('例は記録に残らない', 'score=' not in open(SV, encoding='utf-8').read())
    # 契約とランダム任務
    goto('契約'); enter(); until('契約', 5, 'CONTRACT', '次はここ', 'NEXT'); esc('m'); until('契約の続きが残る', 3, '続きから')
    # 長い貼り付けも取りこぼさない。壊れたコードは、理由を出して待つ
    goto('リプレイを見る'); enter(); until('コードの欄', 3, 'REPLAY', '貼り付ける')
    for c in 'SI1.' + 'A' * 1196: press(c)
    until('長い貼り付け', 5, '1200字'); enter(); until('壊れたコード', 3, '途中で切れているか'); esc()
    goto('ランダム任務'); a = norm(screen()); arrow(RIGHT); ok('番号を変える', a != norm(screen()))
    t0 = time.time(); enter(); go('ランダム任務', 'FWD SENSOR', '#'); log.append(f'ランダム任務の生成と開始 {time.time() - t0:.1f}秒'); time.sleep(4)
    # 大きさを変える
    k.SetConsoleWindowInfo(h(), True, C.byref(RECT(0, 0, 99, 29))); time.sleep(.3)
    k.SetConsoleWindowInfo(h(), True, C.byref(RECT(0, 0, 279, 71))); time.sleep(.6); check('大きさを戻すと描き直す', 'FWD SENSOR')
    esc('q'); p.wait(5); ok(f'終了コード {p.returncode}', p.returncode == 0)
    ok('端末が元に戻る(入力の設定)', mode(i) == MODE); ok('端末が元に戻る(カーソル)', visible())
    # 次に起動しても覚えている
    press('x'); k.FlushConsoleInputBuffer(i); p = start(); until('再起動', 8, 'MENU', '操作訓練'); r = KEY()
    check('途中の任務が選ばれている', '続きから再開'); enter(); until('続きから', 8, 'PAUSE', 'FWD SENSOR'); a = timer(); ok(f'止めた時刻から始まる {a}', a.startswith('0:0') and float(a[2:]) >= 3); press('q'); p.wait(5); ok('再起動後も正常に終わる', p.returncode == 0)
except Exception as e: log.append(f'FAIL {type(e).__name__} {e}'); p.kill()
for x in (SV, SV + '.bak'):
    if os.path.exists(x): os.remove(x)
open(OUT, 'w', encoding='utf-8').write('\n'.join(log))
