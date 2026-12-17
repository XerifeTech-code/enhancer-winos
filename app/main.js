// Enhancer WinOS — widgets da área de trabalho + painel de configurações
// (a barra de tarefas é a do próprio Windows, modificada pelo módulo em bin\)
const { app, BrowserWindow, ipcMain, screen, nativeTheme, systemPreferences, Menu, net } = require('electron');
const { spawn, execFile } = require('child_process');
const os = require('os');
const path = require('path');
const fs = require('fs');

const RAIZ = path.join(__dirname, '..');
const CONFIG = path.join(__dirname, 'config.json');
const CONFIG_BARRA = path.join(RAIZ, 'config', 'barra.json');
const TRAVA = path.join(RAIZ, 'config', 'desligado-por-seguranca.txt');
const FUNDOS = path.join(RAIZ, 'fundos');
const querPainel = process.argv.includes('--painel');

if (!app.requestSingleInstanceLock()) { app.quit(); } else if (process.argv.includes('--sair')) { app.quit(); }
app.on('second-instance', (_e, argv) => { if (argv.includes('--sair')) return app.quit(); if (argv.includes('--assistente')) abrirAssistente(); if (argv.includes('--painel')) abrirPainel(); if (argv.includes('--menu')) alternarMenu(); if (argv.includes('--central')) alternarCentral(); });

const lerJson = (f, padrao = {}) => { try { return JSON.parse(fs.readFileSync(f, 'utf8').replace(/^﻿/, '')); } catch { return padrao; } };
const lerConfig = () => lerJson(CONFIG, { widgets: true });

let widgets, painel;
function area() {
  const { workArea } = screen.getPrimaryDisplay();
  const c = lerConfig(), W = Math.round(300 * Math.max(.8, Math.min(1.4, +c.widgets_escala || 1)));
  const x = c.widgets_lado === 'esquerda' ? workArea.x + 14 : workArea.x + workArea.width - W - 14;
  return { x, y: workArea.y + 14, width: W, height: workArea.height - 28 };
}

function criarWidgets() {
  if (lerConfig().widgets === false) return;
  widgets = new BrowserWindow({
    ...area(),
    frame: false, transparent: true, backgroundColor: '#00000000', roundedCorners: false, thickFrame: false,
    resizable: false, minimizable: false, skipTaskbar: true, hasShadow: false, show: false, alwaysOnTop: true, focusable: false,
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false }
  });
  widgets.setIgnoreMouseEvents(true, { forward: true });
  widgets.loadFile('widgets.html');
  widgets.once('ready-to-show', () => {
    widgets.showInactive();
    // Cria por cima (para a transparência funcionar) e depois manda para trás de todas as janelas
    setTimeout(() => { widgets.setAlwaysOnTop(false); mandarParaTras(widgets); }, 400);
  });
  widgets.on('closed', () => { widgets = null; });
}

function mandarParaTras(win) {
  if (!win || win.isDestroyed()) return;
  const h = win.getNativeWindowHandle().readBigUInt64LE(0).toString();
  ps(['-File', path.join(__dirname, 'tras.ps1'), '-Handle', h]);
}

function ps(args) {
  return new Promise(res => {
    const p = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', ...args], { windowsHide: true });
    let saida = ''; p.stdout.on('data', d => saida += d); p.on('close', () => res(saida.trim())); p.on('error', () => res(''));
  });
}

function abrirPainel() {
  if (painel && !painel.isDestroyed()) { painel.show(); painel.focus(); return; }
  nativeTheme.themeSource = 'dark';
  painel = new BrowserWindow({
    width: 980, height: 680, minWidth: 760, minHeight: 520, title: 'Enhancer WinOS',
    backgroundMaterial: 'mica', backgroundColor: '#00000000', autoHideMenuBar: true,
    titleBarStyle: 'hidden', titleBarOverlay: { color: '#00000000', symbolColor: '#ffffff', height: 40 },
    icon: path.join(__dirname, 'icone.ico'), show: false,
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false }
  });
  painel.loadFile('painel.html');
  painel.once('ready-to-show', () => painel.show());
  painel.on('closed', () => { painel = null; if (!widgets && !menu && !central) app.quit(); });
}

// ---- comunicação com as telas ----
ipcMain.handle('config', () => lerConfig());
ipcMain.handle('cor', () => '#' + systemPreferences.getAccentColor().slice(0, 6));
ipcMain.handle('barra:ler', () => lerJson(CONFIG_BARRA));
ipcMain.handle('barra:salvar', (_e, c) => {
  fs.mkdirSync(path.dirname(CONFIG_BARRA), { recursive: true });
  fs.writeFileSync(CONFIG_BARRA, JSON.stringify(c, null, 2));   // o módulo da barra relê sozinho em ~1 s
  return true;
});
ipcMain.handle('app:salvar', (_e, mudancas) => salvarApp(mudancas));
function salvarApp(mudancas) {
  const c = { ...lerConfig(), ...mudancas };
  fs.writeFileSync(CONFIG, JSON.stringify(c, null, 2));
  if (c.widgets === false && widgets) widgets.close();
  else if (c.widgets !== false && !widgets) criarWidgets();
  else if (widgets) { const lado = widgets.getBounds().x; widgets.setBounds(area()); if (widgets.getBounds().x !== lado) mandarParaTras(widgets); widgets.webContents.send('config:mudou', c); }
  if (painel && !painel.isDestroyed()) painel.webContents.send('config:mudou', c);
  if ('central_aparencia' in mudancas) [central, notif].forEach(j => { if (j && !j.isDestroyed()) { aplicarEfeito(j, c); j.webContents.send('config:mudou', c); } });
  return c;
}
ipcMain.handle('fundos:listar', () => fs.readdirSync(FUNDOS).filter(f => /\.(png|jpe?g)$/i.test(f))
  .sort((a, b) => /\.jpe?g$/i.test(b) - /\.jpe?g$/i.test(a) || a.localeCompare(b))
  .map(f => ({ nome: f.replace(/\.(png|jpe?g)$/i, ''), arquivo: 'file:///' + path.join(FUNDOS, f).replace(/\\/g, '/') })));
const arquivoFundo = nome => ['.jpg', '.jpeg', '.png'].map(x => path.join(FUNDOS, nome + x)).find(p => fs.existsSync(p));
ipcMain.handle('fundo:aplicar', async (_e, nome) => {
  if (!/^[\w-]+$/.test(nome)) return false;
  const arq = arquivoFundo(nome); if (!arq) return false;
  await ps(['-File', path.join(__dirname, 'fundo.ps1'), '-Arquivo', arq]);
  return true;
});
ipcMain.handle('estado', async () => {
  const vigia = await ps(['-Command', "if (Get-Process enhancer-barra -ErrorAction SilentlyContinue) { 'sim' } else { 'nao' }"]);
  return { desligado: fs.existsSync(TRAVA) ? fs.readFileSync(TRAVA, 'utf8') : null, vigia: vigia === 'sim' };
});
// A versão 0.6.0 desligava a barra por engano (contava os reinícios normais do assistente como erro).
// Esse aviso antigo é apagado ao abrir o app e o vigia volta; o vigia novo só para em erro de verdade.
function limparAvisoFalso() {
  try {
    if (fs.existsSync(TRAVA) && /reiniciou 3 vezes/.test(fs.readFileSync(TRAVA, 'utf8'))) {
      fs.unlinkSync(TRAVA);
      spawn(path.join(RAIZ, 'bin', 'enhancer-barra.exe'), ['--vigiar'], { detached: true, stdio: 'ignore' }).unref();
    }
  } catch {}
}
ipcMain.handle('religar', () => {
  try { fs.unlinkSync(TRAVA); } catch {}
  spawn(path.join(RAIZ, 'bin', 'enhancer-barra.exe'), ['--vigiar'], { detached: true, stdio: 'ignore' }).unref();
  return true;
});
ipcMain.handle('restaurar', async () => {
  fecharTopo(); ligarCantos(false);
  await ps(['-File', path.join(RAIZ, 'restaurar.ps1')]);
  app.quit();
});

app.whenReady().then(() => {
  prepararConfig();
  limparAvisoFalso();
  const modo = modoAssistente();
  if (modo === 'primeiro') abrirAssistente();          // primeira vez: nada muda até a pessoa clicar em Aplicar
  else {
    iniciarJanelas();
    if (process.argv.includes('--assistente') || (modo === 'novidades' && lerConfig().versao_vista !== VERSAO)) { salvarConfigSo({ versao_vista: VERSAO }); abrirAssistente(); }
    else if (lerConfig().versao_vista !== VERSAO) salvarConfigSo({ versao_vista: VERSAO });
  }
  setTimeout(verificarAtualizacao, 20000); setInterval(verificarAtualizacao, 6 * 3600000);
  fs.watchFile(CONFIG_BARRA, { interval: 1500 }, () => {
    if (!lerConfig().assistente_feito) return;
    aplicarRecursos();
    if (menuLigado() && !menu) criarMenu(); else if (!menuLigado() && menu) { menu.destroy(); menu = null; }
    if (centralLigada() && !central) criarCentral(); else if (!centralLigada() && central) { central.destroy(); central = null; }
    if (centralLigada() && !notif) criarNotif(); else if (!centralLigada() && notif) { notif.destroy(); notif = null; }
  });
  if (querPainel) abrirPainel();
  // quando a barra do Windows reinicia, a tela "muda" e a janela perde as opções: reaplica
  screen.on('display-metrics-changed', () => {
    if (!widgets) return;
    widgets.setBounds(area()); widgets.setSkipTaskbar(true); mandarParaTras(widgets);
  });
  setInterval(() => {
    if (!widgets || widgets.isDestroyed()) return;
    widgets.setSkipTaskbar(true);
    // o Windows minimiza a janela quando a barra reinicia (ou com Win+D): volta para o lugar
    if (widgets.isMinimized() || !widgets.isVisible()) { widgets.restore(); widgets.showInactive(); widgets.setBounds(area()); mandarParaTras(widgets); }
  }, 3000);
});

// ================= Menu Iniciar (Modelo A, estilo Launchpad) =================
const MENU_SALVO = path.join(RAIZ, 'config', 'menu.json');
const WM_ENHANCER_MENU = 0x8045;   // a barra (botão Iniciar) e o vigia (tecla Windows) mandam esta mensagem
let menu = null, listaApps = null, listaEm = 0, atualizando = null, fundoAtual = '', fechadoEm = 0;
const menuLigado = () => lerJson(CONFIG_BARRA).menu_iniciar !== false;

function atualizarApps() {
  if (atualizando) return atualizando;
  atualizando = new Promise(res => {
    execFile('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', path.join(__dirname, 'apps.ps1')],
      { windowsHide: true, maxBuffer: 16 * 1024 * 1024, encoding: 'utf8' }, (err, saida) => {
        try { const l = JSON.parse(saida.trim()); listaApps = Array.isArray(l) ? l : [l]; listaEm = Date.now(); } catch {}
        atualizando = null; res(listaApps);
      });
  });
  return atualizando;
}

function lerFundo() {
  return new Promise(res => execFile('reg', ['query', 'HKCU\\Control Panel\\Desktop', '/v', 'WallPaper'], { windowsHide: true }, (e, s) => {
    const m = /WallPaper\s+REG_SZ\s+(.+)/i.exec(s || ''); res(m ? m[1].trim() : '');
  }));
}

function criarMenu() {
  const { workArea } = screen.getPrimaryDisplay();
  menu = new BrowserWindow({
    ...workArea, frame: false, show: false, skipTaskbar: true, resizable: false, movable: false, minimizable: false, maximizable: false,
    backgroundColor: '#0b0f2a', title: 'Enhancer WinOS - Menu Iniciar', alwaysOnTop: true, roundedCorners: false, thickFrame: false,
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, backgroundThrottling: false }
  });
  menu.on('page-title-updated', e => e.preventDefault());
  menu.loadFile('menu.html');
  menu.hookWindowMessage(WM_ENHANCER_MENU, () => alternarMenu());
  menu.on('blur', () => fecharMenu());
  menu.on('closed', () => { menu = null; });
  atualizarApps();
  lerFundo().then(f => fundoAtual = f);
}

async function alternarMenu() {
  if (!menu) { if (!menuLigado()) return; criarMenu(); await new Promise(r => menu.webContents.once('did-finish-load', r)); }
  if (menu.isVisible()) return fecharMenu();
  if (Date.now() - fechadoEm < 350) return;   // o clique no botão Iniciar que acabou de fechar o menu
  if (!listaApps) await atualizarApps();
  else if (Date.now() - listaEm > 5 * 60 * 1000) atualizarApps().then(l => { if (menu && menu.isVisible()) menu.webContents.send('menu:abrir', { lista: l, salvo: lerJson(MENU_SALVO, null) }); });
  const { workArea } = screen.getPrimaryDisplay();
  menu.setBounds(workArea);
  fundoAtual = (await lerFundo()) || fundoAtual;
  menu.webContents.send('menu:abrir', { lista: listaApps || [], salvo: lerJson(MENU_SALVO, null), fundo: fundoAtual,
    cor: '#' + systemPreferences.getAccentColor().slice(0, 6), usuario: os.userInfo().username, escala: lerConfig().menu_escala || 1, estiloFundo: lerConfig().menu_fundo || 'desfocado', recentes: await arquivosRecentes() });
  menu.show(); menu.moveTop(); menu.focus(); menu.webContents.focus();
}

function fecharMenu() {
  if (!menu || !menu.isVisible()) return;
  fechadoEm = Date.now();
  menu.webContents.send('menu:fechar');
  setTimeout(() => { if (menu && !menu.isDestroyed()) menu.hide(); }, 170);
}

const PASTAS_CONHECIDAS = {
  '{6D809377-6AF0-444B-8957-A3773F02200E}': process.env.ProgramW6432 || process.env.ProgramFiles,
  '{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}': process.env['ProgramFiles(x86)'],
  '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}': path.join(process.env.windir || 'C:\\Windows', 'System32'),
  '{F38BF404-1D43-42F2-9305-67DE0B28FC23}': process.env.windir,
  '{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}': path.join(process.env.windir || 'C:\\Windows', 'SysWOW64'),
};
function caminhoDoApp(id) {
  const m = /^(\{[0-9A-F-]+\})\\(.+)$/i.exec(id);
  if (m && PASTAS_CONHECIDAS[m[1].toUpperCase()]) return path.join(PASTAS_CONHECIDAS[m[1].toUpperCase()], m[2]);
  if (/^[a-z]:\\/i.test(id)) return id;
  return null;
}
const rodar = (exe, args) => spawn(exe, args, { detached: true, stdio: 'ignore', windowsHide: false }).unref();

const PASTA_RECENTES = path.join(process.env.APPDATA || '', 'Microsoft', 'Windows', 'Recent');
async function arquivosRecentes() {
  try {
    const nomes = (await fs.promises.readdir(PASTA_RECENTES)).filter(n => n.toLowerCase().endsWith('.lnk'));
    const comData = await Promise.all(nomes.map(async n => ({ n, t: (await fs.promises.stat(path.join(PASTA_RECENTES, n))).mtimeMs })));
    return comData.sort((a, b) => b.t - a.t).slice(0, 40).map(x => x.n.slice(0, -4));
  } catch { return []; }
}
ipcMain.on('menu:fechar', () => fecharMenu());
ipcMain.on('menu:salvar', (_e, dados) => { try { fs.writeFileSync(MENU_SALVO, JSON.stringify(dados)); } catch {} });
ipcMain.on('menu:acao', (_e, acao, arg) => {
  const id = typeof arg === 'string' ? arg : '';
  switch (acao) {
    case 'abrir': if (id) rodar('explorer.exe', ['shell:AppsFolder\\' + id]); break;
    case 'admin': if (id) ps(['-Command', `Start-Process -Verb RunAs -FilePath '${(caminhoDoApp(id) || 'shell:AppsFolder\\' + id).replace(/'/g, "''")}'`]); break;
    case 'local': { const c = caminhoDoApp(id); if (c) rodar('explorer.exe', ['/select,', c]); else rodar('explorer.exe', ['shell:AppsFolder']); fecharMenu(); break; }
    case 'desinstalar': rodar('explorer.exe', ['ms-settings:appsfeatures']); break;
    case 'pesquisar': rodar('explorer.exe', ['search-ms:query=' + encodeURIComponent(id) + '&crumb=location:' + encodeURIComponent(os.homedir())]); fecharMenu(); break;
    case 'config': rodar('explorer.exe', ['ms-settings:']); break;
    case 'ajuste': if (/^ms-settings:[a-z0-9-]*$/i.test(id)) rodar('explorer.exe', [id]); break;
    case 'arquivo': if (id && !/[\\/]/.test(id)) rodar('explorer.exe', [path.join(PASTA_RECENTES, id + '.lnk')]); break;
    case 'bloquear': rodar('rundll32.exe', ['user32.dll,LockWorkStation']); break;
    case 'suspender': ps(['-Command', "Add-Type -AssemblyName System.Windows.Forms; [void][System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)"]); break;
    case 'reiniciar': rodar('shutdown.exe', ['/r', '/t', '0']); break;
    case 'desligar': rodar('shutdown.exe', ['/s', '/t', '0']); break;
  }
});
// ================= Central de Controle =================
const WM_ENHANCER_CENTRAL = 0x8046;   // botão da bandeja (Wi‑Fi/som/bateria) e Win+A
const CENTRAL_W = 360;
let central = null, centralFechadaEm = 0, ajudante = null, filaAjudante = [], bufAjudante = '';
const centralLigada = () => lerJson(CONFIG_BARRA).central !== false;

function iniciarAjudante() {
  if (ajudante) return;
  ajudante = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', path.join(__dirname, 'central.ps1')], { windowsHide: true });
  ajudante.stdout.setEncoding('utf8');
  ajudante.stdout.on('data', d => {
    bufAjudante += d; let i;
    while ((i = bufAjudante.indexOf('\n')) >= 0) {
      const linha = bufAjudante.slice(0, i).trim(); bufAjudante = bufAjudante.slice(i + 1);
      const p = filaAjudante.shift(); if (!p) continue;
      try { p(JSON.parse(linha)); } catch { p({}); }
    }
  });
  ajudante.on('exit', () => { ajudante = null; filaAjudante.splice(0).forEach(p => p({ erro: 'ajudante fechou' })); });
}
function pedir(q) {
  iniciarAjudante();
  return new Promise(res => {
    const t = setTimeout(() => res({ erro: 'demorou' }), 8000);
    filaAjudante.push(r => { clearTimeout(t); res(r); });
    ajudante.stdin.write(JSON.stringify(q) + '\n');
  });
}

function posCentral(h) {
  const { workArea } = screen.getPrimaryDisplay();
  const alt = Math.min(h || 470, workArea.height - 24);
  // com a barra de cima ligada, a central fica pendurada logo abaixo dela (como no Mac); sem ela, perto da barra de tarefas
  const emCima = topo && !topo.isDestroyed() && topo.isVisible();
  return { x: workArea.x + workArea.width - CENTRAL_W - (emCima ? 8 : 12), y: emCima ? workArea.y + 6 : workArea.y + workArea.height - alt - 12, width: CENTRAL_W, height: alt };
}

function criarCentral() {
  central = new BrowserWindow({
    ...posCentral(), frame: false, show: false, skipTaskbar: true, resizable: false, movable: false, minimizable: false, maximizable: false,
    backgroundMaterial: efeitoCentral(), backgroundColor: '#00000000', title: 'Enhancer WinOS - Central', alwaysOnTop: true,
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, backgroundThrottling: false }
  });
  central.on('page-title-updated', e => e.preventDefault());
  central.loadFile('central.html');
  central.hookWindowMessage(WM_ENHANCER_CENTRAL, () => alternarCentral());
  central.on('blur', () => fecharCentral());
  central.on('closed', () => { central = null; });
  iniciarAjudante();
}

async function alternarCentral() {
  if (!central) { if (!centralLigada()) return; criarCentral(); await new Promise(r => central.webContents.once('did-finish-load', r)); }
  if (central.isVisible()) return fecharCentral();
  if (Date.now() - centralFechadaEm < 350) return;
  central.setBounds(posCentral(central.getBounds().height));
  central.webContents.send('menu:abrir', { cor: '#' + systemPreferences.getAccentColor().slice(0, 6) });
  central.show(); central.moveTop(); central.focus(); central.webContents.focus();
}
function fecharCentral() {
  if (!central || !central.isVisible()) return;
  centralFechadaEm = Date.now();
  central.webContents.send('menu:fechar');
  setTimeout(() => { if (central && !central.isDestroyed()) central.hide(); }, 120);
}

ipcMain.handle('central:cmd', (_e, q) => pedir(q));
ipcMain.on('central:fechar', () => fecharCentral());
ipcMain.on('central:altura', (_e, h) => { if (central && h > 100) central.setBounds(posCentral(h)); });
ipcMain.on('central:acao', (_e, a) => {
  switch (a) {
    case 'captura': fecharCentral(); setTimeout(() => rodar('explorer.exe', ['ms-screenclip:']), 250); break;
    case 'projetar': fecharCentral(); setTimeout(() => pedir({ c: 'teclas', v: [0x5B, 0x50] }), 200); break;
    case 'notificacoes': fecharCentral(); setTimeout(() => alternarNotif(), 150); break;
    case 'emoji': fecharCentral(); setTimeout(() => pedir({ c: 'teclas', v: [0x5B, 0xBE] }), 250); break;
    case 'celular': { fecharCentral();   // LocalSend (estilo AirDrop) se estiver instalado; senão o Vincular ao Celular do Windows
      const ls = [path.join(process.env.ProgramW6432 || process.env.ProgramFiles || '', 'LocalSend', 'localsend_app.exe'), path.join(process.env.LOCALAPPDATA || '', 'Programs', 'LocalSend', 'localsend_app.exe')].find(p => fs.existsSync(p));
      if (ls) rodar(ls, []); else rodar('explorer.exe', ['shell:AppsFolder\\Microsoft.YourPhone_8wekyb3d8bbwe!App']); break; }
    case 'suspender': fecharCentral(); setTimeout(() => ps(['-Command', "Add-Type -AssemblyName System.Windows.Forms; [void][System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)"]), 300); break;
    case 'bloquear': fecharCentral(); rodar('rundll32.exe', ['user32.dll,LockWorkStation']); break;
    case 'painel': fecharCentral(); abrirPainel(); break;
    case 'config': fecharCentral(); rodar('explorer.exe', ['ms-settings:']); break;
  }
});

// aparência da Central e das Notificações (botão direito nelas): acrílico, mica ou sólido
const EFEITOS = { acrilico: 'acrylic', mica: 'mica', solido: 'none' };
const efeitoCentral = () => EFEITOS[(lerConfig().central_aparencia || {}).efeito] || 'acrylic';
function aplicarEfeito(j, c) { try { j.setBackgroundMaterial(EFEITOS[(c.central_aparencia || {}).efeito] || 'acrylic'); } catch { } }

// ================= Central de notificações (relógio da barra e Win+N) =================
const WM_ENHANCER_NOTIF = 0x8047;
const NOTIF_W = 380;
let notif = null, notifFechadaEm = 0;
function posNotif() {
  const { workArea } = screen.getPrimaryDisplay();
  return { x: workArea.x + workArea.width - NOTIF_W - 12, y: workArea.y + 12, width: NOTIF_W, height: workArea.height - 24 };
}
function criarNotif() {
  notif = new BrowserWindow({
    ...posNotif(), frame: false, show: false, skipTaskbar: true, resizable: false, movable: false, minimizable: false, maximizable: false,
    backgroundMaterial: efeitoCentral(), backgroundColor: '#00000000', title: 'Enhancer WinOS - Notificações', alwaysOnTop: true,
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, backgroundThrottling: false }
  });
  notif.on('page-title-updated', e => e.preventDefault());
  notif.loadFile('notificacoes.html');
  notif.hookWindowMessage(WM_ENHANCER_NOTIF, () => alternarNotif());
  notif.on('blur', () => { if (!notifSegura) fecharNotif(); });
  notif.on('closed', () => { notif = null; });
  iniciarAjudante();
}
let notifSegura = false;
async function alternarNotif() {
  if (!notif) { if (!centralLigada()) return; criarNotif(); await new Promise(r => notif.webContents.once('did-finish-load', r)); }
  if (notif.isVisible()) return fecharNotif();
  if (Date.now() - notifFechadaEm < 350) return;
  notif.setBounds(posNotif());
  notif.webContents.send('menu:abrir', { cor: '#' + systemPreferences.getAccentColor().slice(0, 6) });
  notif.show(); notif.moveTop(); notif.focus(); notif.webContents.focus();
}
function fecharNotif() {
  if (!notif || !notif.isVisible()) return;
  notifFechadaEm = Date.now();
  notif.webContents.send('menu:fechar');
  setTimeout(() => { if (notif && !notif.isDestroyed()) notif.hide(); }, 160);
}
ipcMain.on('notif:acao', (_e, a, x) => {
  switch (a) {
    case 'fechar': fecharNotif(); break;
    case 'app': if (typeof x === 'string' && x && !/["\r\n]/.test(x)) { fecharNotif(); rodar('explorer.exe', ['shell:AppsFolder\\' + x]); } break;
    case 'config': fecharNotif(); rodar('explorer.exe', ['ms-settings:notifications']); break;
    case 'windows': fecharNotif(); setTimeout(() => pedir({ c: 'teclas', v: [0x5B, 0x4E] }), 200); break;
    case 'central': fecharNotif(); setTimeout(() => alternarCentral(), 150); break;
    case 'segurar': notifSegura = !!x; break;
  }
});

// ================= Widgets: botão direito, edição e dados =================
const TIPOS_WIDGET = {
  relogio: 'Hora e data', semana: 'Semana', calendario: 'Calendário do mês', clima: 'Clima', cotacoes: 'Cotações',
  sistema: 'Desempenho do PC', bateria: 'Bateria', mundial: 'Relógio mundial', nota: 'Lembrete', contagem: 'Contagem regressiva',
  noticias: 'Notícias', tocando: 'Tocando agora', tarefas: 'Tarefas', internet: 'Internet', fones: 'Bateria dos fones e controles', disco: 'Armazenamento',
};
const PADRAO_WIDGETS = ['relogio', 'semana', 'clima', 'cotacoes'];
const listaWidgets = () => { const l = lerConfig().widgets_lista; return Array.isArray(l) ? l.filter(t => TIPOS_WIDGET[t]) : PADRAO_WIDGETS.slice(); };

let editandoWidgets = false;
ipcMain.on('widgets:mouse', (_e, sobre) => { if (widgets && !widgets.isDestroyed() && !editandoWidgets) widgets.setIgnoreMouseEvents(!sobre, { forward: true }); });
ipcMain.on('widgets:ordem', (_e, lista) => { if (Array.isArray(lista)) salvarApp({ widgets_lista: lista.filter(t => TIPOS_WIDGET[t]) }); });
function editarWidgets(sim) {
  editandoWidgets = sim;
  if (!widgets || widgets.isDestroyed()) return;
  widgets.setIgnoreMouseEvents(!sim, { forward: true });
  if (sim) { widgets.setAlwaysOnTop(true); widgets.moveTop(); } else { widgets.setAlwaysOnTop(false); mandarParaTras(widgets); }
  widgets.webContents.send('widgets:editar', sim);
}
ipcMain.on('widgets:editar', (_e, sim) => editarWidgets(!!sim));
ipcMain.on('widgets:menu', (_e, tipo) => {
  const c = lerConfig(), lista = listaWidgets(), livres = Object.keys(TIPOS_WIDGET).filter(t => !lista.includes(t));
  const radio = (rot, chave, valor, atual) => ({ label: rot, type: 'radio', checked: atual === valor, click: () => salvarApp({ [chave]: valor }) });
  const m = Menu.buildFromTemplate([
    { label: 'Editar e mover widgets', click: () => editarWidgets(true) },
    ...(tipo && TIPOS_WIDGET[tipo] ? [{ label: `Remover "${TIPOS_WIDGET[tipo]}"`, click: () => salvarApp({ widgets_lista: lista.filter(t => t !== tipo) }) }] : []),
    { label: 'Adicionar widget', enabled: livres.length > 0, submenu: livres.length ? livres.map(t => ({ label: TIPOS_WIDGET[t], click: () => salvarApp({ widgets_lista: [...lista, t] }) })) : [{ label: 'Todos já estão na tela', enabled: false }] },
    { type: 'separator' },
    { label: 'Estilo', submenu: [radio('Escuro', 'widgets_estilo', 'escuro', c.widgets_estilo || 'escuro'), radio('Vidro claro', 'widgets_estilo', 'vidro', c.widgets_estilo), radio('Colorido', 'widgets_estilo', 'colorido', c.widgets_estilo)] },
    { label: 'Tamanho', submenu: [['Pequeno', .85], ['Normal', 1], ['Grande', 1.2], ['Muito grande', 1.4]].map(([r, v]) => radio(r, 'widgets_escala', v, +(c.widgets_escala || 1))) },
    { label: 'Lado da tela', submenu: [radio('Direita', 'widgets_lado', 'direita', c.widgets_lado || 'direita'), radio('Esquerda', 'widgets_lado', 'esquerda', c.widgets_lado)] },
    { type: 'separator' },
    { label: 'Mais opções dos widgets…', click: () => { abrirPainel(); setTimeout(() => painel?.webContents.send('painel:ir', 'widgets'), 600); } },
    { label: 'Esconder todos os widgets', click: () => salvarApp({ widgets: false }) },
  ]);
  m.popup({ window: widgets });
});

// notícias (RSS do g1) e teste de internet: feitos aqui porque o site não libera acesso direto pela página
let noticiasCache = { em: 0, itens: [] };
ipcMain.handle('noticias', async () => {
  if (Date.now() - noticiasCache.em < 10 * 60000 && noticiasCache.itens.length) return noticiasCache.itens;
  try {
    const xml = await (await net.fetch('https://g1.globo.com/rss/g1/')).text();
    const itens = [...xml.matchAll(/<item>[\s\S]*?<title>(?:<!\[CDATA\[)?([\s\S]*?)(?:\]\]>)?<\/title>[\s\S]*?<link>([\s\S]*?)<\/link>/g)]
      .slice(0, 6).map(m => ({ titulo: m[1].trim(), link: m[2].trim() }));
    if (itens.length) noticiasCache = { em: Date.now(), itens };
  } catch {}
  return noticiasCache.itens;
});
ipcMain.on('abrir:link', (_e, url) => { if (/^https:\/\//.test(url)) rodar('explorer.exe', [url]); });
ipcMain.handle('internet', async () => {
  const t = Date.now();
  try { const r = await net.fetch('https://www.google.com/generate_204', { cache: 'no-store' }); return { online: r.status === 204 || r.ok, ms: Date.now() - t }; }
  catch { return { online: false, ms: null }; }
});
ipcMain.handle('tocando', () => pedir({ c: 'tocando' }));
ipcMain.handle('midia', (_e, v) => pedir({ c: 'midia', v }));

// ---- dados do PC para o widget "Sistema" ----
let cpuAntes = os.cpus();
ipcMain.handle('sistema', () => {
  const agora = os.cpus();
  let ocupado = 0, total = 0;
  agora.forEach((c, i) => {
    const a = cpuAntes[i]?.times || c.times, t = c.times;
    const tot = (t.user + t.nice + t.sys + t.idle + t.irq) - (a.user + a.nice + a.sys + a.idle + a.irq);
    total += tot; ocupado += tot - (t.idle - a.idle);
  });
  cpuAntes = agora;
  return { cpu: total ? Math.round(ocupado / total * 100) : 0, memUsada: os.totalmem() - os.freemem(), memTotal: os.totalmem(), ligadoHa: os.uptime() };
});

// ================= Assistente (primeira vez) e Novidades (depois de atualizar) =================
const CAT = require('./catalogo.js');
const VERSAO = app.getVersion();
const VERSAO_CURTA = VERSAO.split('.').slice(0, 2).join('.');
const OTIMIZAR = path.join(RAIZ, 'otimizar.ps1');
let assistente = null, aplicando = false;

// o que ainda não foi decidido pela pessoa (recursos novos de cada versão, temas, otimização, programas)
function pendentes() {
  const c = lerConfig(), d = c.decididos || [];
  return [...CAT.RECURSOS.map(r => 'recurso:' + r.id), 'temas', 'otim', 'programas'].filter(x => !d.includes(x));
}
function prepararConfig() {
  const c = lerConfig();
  if (c.assistente_feito || c.decididos) return;
  // quem já usava a versão 0.5 (sem assistente): o que já existia fica como está; só o novo é perguntado
  if (fs.existsSync(path.join(RAIZ, 'backup', 'personalize.reg'))) {
    const antigos = CAT.RECURSOS.filter(r => r.desde < '0.6').map(r => 'recurso:' + r.id);
    salvarConfigSo({ assistente_feito: true, decididos: antigos });
  }
}
function salvarConfigSo(m) { const c = { ...lerConfig(), ...m }; fs.writeFileSync(CONFIG, JSON.stringify(c, null, 2)); return c; }
const modoAssistente = () => lerConfig().assistente_feito ? (pendentes().length ? 'novidades' : null) : 'primeiro';

function abrirAssistente() {
  if (assistente && !assistente.isDestroyed()) { assistente.show(); assistente.focus(); return; }
  nativeTheme.themeSource = 'dark';
  assistente = new BrowserWindow({
    width: 1120, height: 740, minWidth: 940, minHeight: 620, title: 'Enhancer WinOS - Assistente',
    backgroundMaterial: 'mica', backgroundColor: '#00000000', autoHideMenuBar: true,
    titleBarStyle: 'hidden', titleBarOverlay: { color: '#00000000', symbolColor: '#ffffff', height: 40 },
    icon: path.join(__dirname, 'icone.ico'), show: false,
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false }
  });
  assistente.on('page-title-updated', e => e.preventDefault());
  assistente.loadFile('assistente.html');
  assistente.once('ready-to-show', () => { assistente.show(); assistente.focus(); });
  // links do anúncio abrem no navegador, nunca dentro do app
  assistente.webContents.setWindowOpenHandler(({ url }) => { if (/^https?:\/\//.test(url) && Date.now() - anuncioClicadoEm < 3000) { anuncioClicadoEm = 0; rodar('explorer.exe', [url]); } return { action: 'deny' }; });
  assistente.webContents.on('will-navigate', e => e.preventDefault());
  assistente.on('closed', () => {
    assistente = null;
    if (!aplicando && lerConfig().assistente_feito) iniciarJanelas();
    if (!widgets && !menu && !central && !painel && !topo) app.quit();
  });
}

function recursosAtuais() {
  const b = lerJson(CONFIG_BARRA, null), c = lerConfig(), r = c.recursos || {};
  if (!b) return null;
  return {
    dock: !fs.existsSync(TRAVA), menu: b.menu_iniciar !== false, central: b.central !== false, widgets: c.widgets !== false,
    tema_escuro: true, iniciar: true, pilhas: false,
    topo: !!r.topo, spotlight: !!r.spotlight, cantos: !!r.cantos, bloqueio: !!r.bloqueio,
  };
}
ipcMain.handle('assistente:info', () => {
  const c = lerConfig();
  return { modo: modoAssistente() || 'novidades', versao: VERSAO, versaoCurta: VERSAO_CURTA, decididos: c.decididos || [],
    temaAtual: c.tema || null, recursosAtuais: recursosAtuais(), mostrarApoio: !c.apoio_pago && c.apoio_visto !== VERSAO };
});
ipcMain.on('assistente:fechar', (_e, como) => {
  const modo = modoAssistente();
  if (como === 'pular' && modo === 'novidades') {
    // "Agora não": guarda como decidido (os recursos novos ficam desligados) para não perguntar de novo
    salvarConfigSo({ decididos: [...new Set([...(lerConfig().decididos || []), ...pendentes()])] });
  }
  if (como === 'painel') abrirPainel();
  assistente?.close();
});

// otimizações e programas que abrem com o Windows
const psJson = args => new Promise(res => execFile('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', ...args],
  { windowsHide: true, maxBuffer: 8 * 1024 * 1024, encoding: 'utf8' }, (_e, s) => { try { res(JSON.parse(String(s).trim().split(/\r?\n/).pop())); } catch { res(null); } }));
ipcMain.handle('otim:lista', async () => (await psJson([OTIMIZAR, '-Lista'])) || []);
ipcMain.handle('otim:inicio', async () => (await psJson([OTIMIZAR, '-Inicializacao'])) || []);
ipcMain.handle('otim:aplicar', (_e, ids) => psJson([OTIMIZAR, '-Aplicar', ids.filter(i => /^\w+$/.test(i)).join(',')]));
ipcMain.handle('otim:desfazer', (_e, ids) => psJson([OTIMIZAR, '-Desfazer', ids === 'todos' ? 'todos' : ids.filter(i => /^\w+$/.test(i)).join(',')]));
ipcMain.handle('otim:inicio-mudar', (_e, id, ligar) => psJson([OTIMIZAR, '-Inicio', String(id), '-Ligar', ligar ? '1' : '0']));

// programas pelo winget
function temWinget() { return new Promise(res => execFile('winget', ['--version'], { windowsHide: true }, e => res(!e))); }
let instaladosCache = null;
async function programasInstalados() {
  if (instaladosCache) return instaladosCache;
  const arq = path.join(os.tmpdir(), 'enhancer-winget.json');
  await new Promise(res => execFile('winget', ['export', '-o', arq, '--accept-source-agreements', '--disable-interactivity'], { windowsHide: true, timeout: 90000 }, () => res()));
  try {
    const j = lerJson(arq, {}); const ids = [];
    (j.Sources || []).forEach(s => (s.Packages || []).forEach(p => ids.push(p.PackageIdentifier)));
    instaladosCache = CAT.PROGRAMAS.map(p => p.id).filter(id => ids.some(x => x.toLowerCase() === id.toLowerCase()));
  } catch { instaladosCache = []; }
  return instaladosCache;
}
ipcMain.handle('programas:info', async () => {
  const winget = await temWinget();
  return { winget, instalados: winget ? await programasInstalados() : [] };
});
function instalarWinget(id) {
  return new Promise(res => {
    const p = spawn('winget', ['install', '--id', id, '-e', '--source', 'winget', '--silent', '--accept-package-agreements', '--accept-source-agreements', '--disable-interactivity'], { windowsHide: true });
    let saida = ''; p.stdout.on('data', d => saida += d); p.stderr.on('data', d => saida += d);
    const t = setTimeout(() => { try { p.kill(); } catch {} }, 20 * 60000);
    p.on('close', cod => { clearTimeout(t); res({ ok: cod === 0 || /instalado com êxito|successfully installed|já instalado|already installed/i.test(saida), cod }); });
    p.on('error', () => { clearTimeout(t); res({ ok: false }); });
  });
}
ipcMain.handle('programas:instalar', async (_e, id) => {
  if (!CAT.PROGRAMAS.some(p => p.id === id)) return { ok: false };
  const r = await instalarWinget(id); instaladosCache = null; return r;
});

// aplica um tema (fundo, vidro do Dock, widgets, menu e central)
async function aplicarTema(id, comFundo, bloqueio) {
  const t = CAT.TEMAS.find(x => x.id === id); if (!t) return false;
  const b = lerJson(CONFIG_BARRA, null);
  if (b) { Object.assign(b, t.barra); fs.writeFileSync(CONFIG_BARRA, JSON.stringify(b, null, 2)); }
  salvarApp({ tema: t.id, widgets_estilo: t.widgets, menu_fundo: t.menu, central_aparencia: t.central });
  if (comFundo) { const arq = arquivoFundo(t.fundo); if (arq) await ps(['-File', path.join(__dirname, 'fundo.ps1'), '-Arquivo', arq, ...(bloqueio ? ['-Bloqueio'] : [])]); }
  return true;
}
ipcMain.handle('tema:aplicar', (_e, id, comFundo) => aplicarTema(id, comFundo !== false, !!(lerConfig().recursos || {}).bloqueio));

ipcMain.handle('assistente:aplicar', async (e, p) => {
  aplicando = true;
  const envia = x => { try { e.sender.send('assistente:progresso', x); } catch {} };
  const r = p.recursos || {}, primeiro = p.modo === 'primeiro';
  const etapas = [];
  if (primeiro || p.tema) etapas.push(['visual', 'Visual do Windows']);
  if (p.otim && p.otim.length) etapas.push(['otim', 'Otimizações']);
  const inicio = Object.entries(p.inicio || {});
  if (inicio.length) etapas.push(['inicio', 'Programas que abrem com o Windows']);
  (p.progs || []).forEach(id => etapas.push(['prog:' + id, 'Instalar ' + (CAT.PROGRAMAS.find(x => x.id === id)?.nome || id)]));
  etapas.push(['fim', 'Ligar os recursos escolhidos']);
  etapas.forEach(([id, texto]) => envia({ id, texto, st: 'espera' }));
  let feito = 0, reiniciar = false;
  const passo = (id, texto, st, detalhe) => { if (st !== 'fazendo') feito++; envia({ id, texto, st, detalhe, feito, total: etapas.length }); };

  // 1) otimizações primeiro: se alguma precisa reiniciar o Explorer, o visual logo abaixo já faz isso
  let explorerOtim = false;
  if (p.otim && p.otim.length) {
    passo('otim', 'Otimizações', 'fazendo', 'Se o Windows pedir permissão, clique em Sim');
    const o = await psJson([OTIMIZAR, '-Aplicar', p.otim.filter(i => /^\w+$/.test(i)).join(',')]);
    if (o && o.ok) {
      reiniciar = !!o.reiniciar; explorerOtim = !!o.explorer;
      const mb = o.liberado_mb ? ` · ${o.liberado_mb >= 1024 ? (o.liberado_mb / 1024).toFixed(1) + ' GB' : o.liberado_mb + ' MB'} liberados` : '';
      passo('otim', 'Otimizações', o.negado ? 'erro' : 'ok', o.negado ? `${o.feitos.length} aplicadas; as que pedem permissão ficaram de fora` : `${o.feitos.length} aplicadas${mb}`);
    } else passo('otim', 'Otimizações', 'erro', 'Não deu para aplicar agora');
  }

  // 2) visual
  if (primeiro) {
    passo('visual', 'Visual do Windows', 'fazendo', 'A barra de tarefas pisca uma vez');
    const t = CAT.TEMAS.find(x => x.id === p.tema);
    const args = ['-File', path.join(RAIZ, 'aplicar.ps1'), '-SemApp'];
    if (t && p.usarFundo) args.push('-Fundo', t.fundo); else args.push('-SemFundo');
    if (r.tema_escuro === false) args.push('-SemTema');
    if (r.dock === false) args.push('-SemBarra');
    if (r.widgets === false) args.push('-SemWidgets');
    if (r.menu === false) args.push('-SemMenu');
    if (r.central === false) args.push('-SemCentral');
    if (r.iniciar === false) args.push('-SemIniciar');
    if (r.bloqueio && t && p.usarFundo) args.push('-Bloqueio');
    await ps(args);
    if (t) await aplicarTema(t.id, false, false);
    passo('visual', 'Visual do Windows', 'ok', t ? 'Tema ' + t.nome : 'Visual aplicado');
  } else {
    if (p.tema) {
      passo('visual', 'Visual do Windows', 'fazendo', 'Trocando o tema');
      await aplicarTema(p.tema, p.usarFundo, !!r.bloqueio);
      passo('visual', 'Visual do Windows', 'ok', 'Tema ' + CAT.TEMAS.find(x => x.id === p.tema).nome);
    }
    if (explorerOtim) await ps(['-Command', 'Stop-Process -Name explorer -Force; Start-Sleep 2; if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe }']);
  }

  // 3) programas que abrem com o Windows
  if (inicio.length) {
    passo('inicio', 'Programas que abrem com o Windows', 'fazendo');
    for (const [id, ligar] of inicio) await psJson([OTIMIZAR, '-Inicio', String(id), '-Ligar', ligar ? '1' : '0']);
    passo('inicio', 'Programas que abrem com o Windows', 'ok', `${inicio.length} alterado(s)`);
  }

  // 4) programas novos (um de cada vez; o winget baixa da fonte oficial)
  for (const id of p.progs || []) {
    const nome = CAT.PROGRAMAS.find(x => x.id === id)?.nome || id;
    passo('prog:' + id, 'Instalar ' + nome, 'fazendo', 'Baixando e instalando…');
    const res = await instalarWinget(id);
    passo('prog:' + id, 'Instalar ' + nome, res.ok ? 'ok' : 'erro', res.ok ? 'Instalado' : 'Não deu para instalar agora (dá para tentar de novo no painel)');
  }
  instaladosCache = null;

  // 5) recursos e decisões
  passo('fim', 'Ligar os recursos escolhidos', 'fazendo');
  const c = lerConfig();
  const recs = { ...(c.recursos || {}) };
  ['topo', 'spotlight', 'cantos', 'bloqueio'].forEach(k => { if (k in r) recs[k] = !!r[k]; });
  const b = lerJson(CONFIG_BARRA, null);
  if (b) {
    b.pilhas = false;   // 0.6.5: Downloads e Lixeira saíram do Dock
    if (!primeiro) { if ('menu' in r) b.menu_iniciar = !!r.menu; if ('central' in r) b.central = !!r.central; }
    fs.writeFileSync(CONFIG_BARRA, JSON.stringify(b, null, 2));
  }
  if (!primeiro && r.bloqueio && !(c.recursos || {}).bloqueio && !(p.tema && p.usarFundo)) {
    const atual = await lerFundo(); if (atual && fs.existsSync(atual)) await ps(['-File', path.join(__dirname, 'fundo.ps1'), '-Arquivo', atual, '-Bloqueio']);
  }
  const dec = new Set(c.decididos || []);
  (p.passos || []).forEach(s => { if (s === 'tema') dec.add('temas'); if (s === 'otim') dec.add('otim'); if (s === 'programas') dec.add('programas'); });
  Object.keys(r).forEach(k => dec.add('recurso:' + k));
  salvarApp({ recursos: recs, assistente_feito: true, decididos: [...dec], ...('widgets' in r && !primeiro ? { widgets: !!r.widgets } : {}) });
  iniciarJanelas();
  passo('fim', 'Ligar os recursos escolhidos', 'ok');
  aplicando = false;
  return { ok: true, reiniciar };
});

// apoio opcional por Pix (R$ 1,99). O programa continua grátis e completo; os anúncios são de patrocinadores.
const SITE = 'https://xerifetech.com/?rest_route=/xerife-vendas/v1/';
let idAparelho = null;
async function aparelho() {
  if (idAparelho) return idAparelho;
  const guid = await new Promise(res => execFile('reg', ['query', 'HKLM\\SOFTWARE\\Microsoft\\Cryptography', '/v', 'MachineGuid', '/reg:64'], { windowsHide: true },
    (_e, s) => { const m = /MachineGuid\s+REG_SZ\s+(\S+)/i.exec(s || ''); res(m ? m[1] : os.hostname()); }));
  idAparelho = require('crypto').createHash('sha256').update('enhancer-winos:' + guid).digest('hex');
  return idAparelho;
}
async function postarSite(rota, corpo) {
  const r = await net.fetch(SITE + rota, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(corpo) });
  return r.json();
}
ipcMain.handle('apoio:pix', async () => {
  try {
    const j = await postarSite('apoio/pix', { aparelho: await aparelho(), nome: os.userInfo().username.slice(0, 40), tipo: 'chave', programa: 'Enhancer WinOS' });
    if (!j || !j.id) return { ok: false, erro: j && (j.message || j.erro) };
    return { ok: true, ...j };
  } catch (err) { return { ok: false, erro: String(err.message || err) }; }
});
ipcMain.handle('apoio:status', async (_e, id) => {
  try { return await postarSite('apoio/status', { aparelho: await aparelho(), id }); } catch { return { pago: false }; }
});
ipcMain.on('apoio:visto', () => salvarConfigSo({ apoio_visto: VERSAO }));
// anúncio 728x90 dos patrocinadores: servido em http://localhost:<porta>/ad/728x90 (origem separada da tela do app),
// e o que ele quiser abrir só abre logo depois de um clique de verdade nele
let anuncioClicadoEm = 0, portaAnuncio = 0;
ipcMain.on('anuncio:clique', () => { anuncioClicadoEm = Date.now(); });
ipcMain.handle('anuncio:url', async () => {
  if (!portaAnuncio) {
    const http = require('http');
    const K = 'b49762c04222fa5109e9c277a0524468';
    const pagina = `<!doctype html><html><head><meta charset="utf-8"><meta name="referrer" content="no-referrer-when-downgrade"><style>html,body{margin:0;padding:0;background:transparent;overflow:hidden}body{width:728px;height:90px}</style></head><body>`
      + `<script>atOptions = { 'key' : '${K}', 'format' : 'iframe', 'height' : 90, 'width' : 728, 'params' : {} };</script><script data-cfasync="false" src="https://bauval.org/22/${K}"></script></body></html>`;
    const srv = http.createServer((req, res) => {
      if (!/^localhost(:\d+)?$/i.test(String(req.headers.host || '')) || req.url !== '/ad/728x90') { res.writeHead(404); return res.end(); }
      res.writeHead(200, { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store', 'x-content-type-options': 'nosniff',
        'content-security-policy': "default-src 'none'; script-src 'unsafe-inline' https:; frame-src https:; img-src https: data:; style-src 'unsafe-inline' https:; connect-src https:; media-src https:; base-uri 'none'; form-action 'none'" });
      res.end(pagina);
    });
    await new Promise(r => srv.listen(0, '127.0.0.1', r));
    portaAnuncio = srv.address().port;
  }
  return `http://localhost:${portaAnuncio}/ad/728x90`;
});
ipcMain.on('apoio:pago', () => salvarConfigSo({ apoio_pago: true }));

// ================= Atualização dentro do app =================
const REPO = 'XerifeTech-code/enhancer-winos';
const URL_INSTALADOR = `https://github.com/${REPO}/releases/latest/download/Enhancer-WinOS-Instalador.exe`;
let novaVersao = null;
const maior = (a, b) => { const x = a.split('.').map(Number), y = b.split('.').map(Number); for (let i = 0; i < 3; i++) { if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0); } return false; };
async function verificarAtualizacao() {
  try {
    const j = await (await net.fetch(`https://api.github.com/repos/${REPO}/releases/latest`, { headers: { 'User-Agent': 'Enhancer-WinOS', Accept: 'application/vnd.github+json' } })).json();
    const v = String(j.tag_name || '').replace(/^v/, '');
    novaVersao = v && maior(v, VERSAO) ? { versao: v, notas: String(j.body || '').slice(0, 4000), data: j.published_at } : null;
    // correção (mesma 0.x, só muda o último número): instala sozinha, sem perguntar; as escolhas da pessoa continuam
    const correcao = novaVersao && v.split('.').slice(0, 2).join('.') === VERSAO.split('.').slice(0, 2).join('.');
    const hoje = new Date().toISOString().slice(0, 10);
    if (correcao && !telaCheia && lerConfig().auto_tentou !== v + '@' + hoje) {
      salvarConfigSo({ auto_tentou: v + '@' + hoje });
      const r = await baixarEInstalar(null);
      if (r.ok) return { atual: VERSAO, nova: novaVersao, instalando: true };
    }
    if (novaVersao && lerConfig().avisou_versao !== v) {
      salvarConfigSo({ avisou_versao: v });
      const { Notification } = require('electron');
      if (Notification.isSupported()) {
        const n = new Notification({ title: 'Nova versão do Enhancer WinOS', body: `A versão ${v} chegou. Clique para atualizar: suas configurações continuam iguais.`, icon: path.join(__dirname, 'icone.png') });
        n.on('click', () => { abrirPainel(); setTimeout(() => painel?.webContents.send('painel:ir', 'atualizacoes'), 700); });
        n.show();
      }
    }
    if (painel && !painel.isDestroyed()) painel.webContents.send('atualizacao:info', { atual: VERSAO, nova: novaVersao });
  } catch {}
  return { atual: VERSAO, nova: novaVersao };
}
ipcMain.handle('atualizacao:verificar', () => verificarAtualizacao());
ipcMain.handle('atualizacao:instalar', e => baixarEInstalar(p => { if (!e.sender.isDestroyed()) e.sender.send('atualizacao:progresso', p); }));
async function baixarEInstalar(progresso) {
  const destino = path.join(os.tmpdir(), 'Enhancer-WinOS-Atualizacao.exe');
  try {
    const r = await net.fetch(URL_INSTALADOR);
    if (!r.ok) return { ok: false, erro: 'Não deu para baixar (' + r.status + ')' };
    const total = +r.headers.get('content-length') || 0; let lido = 0;
    const arq = fs.createWriteStream(destino); const leitor = r.body.getReader();
    for (;;) {
      const { done, value } = await leitor.read(); if (done) break;
      arq.write(Buffer.from(value)); lido += value.length;
      if (total && progresso) progresso(Math.round(lido / total * 100));
    }
    await new Promise(res => arq.end(res));
    if (total && lido < total) return { ok: false, erro: 'O download foi interrompido' };
  } catch (err) { return { ok: false, erro: String(err.message || err) }; }
  // o instalador roda escondido depois que o app fecha; no fim ele mesmo abre o app de novo (com as Novidades)
  const script = path.join(os.tmpdir(), 'enhancer-atualizar.ps1');
  const q = s => String(s).replace(/'/g, "''");
  const logInst = path.join(os.tmpdir(), 'enhancer-atualizar-instalador.log');
  fs.writeFileSync(script, '\ufeff' + [
    `$log = '${q(path.join(os.tmpdir(), 'enhancer-atualizar.log'))}'`,
    `function Anotar($t) { Add-Content $log ((Get-Date -Format 'dd/MM HH:mm:ss') + ' ' + $t) }`,
    `Anotar 'atualizacao ${VERSAO} -> ${q(novaVersao?.versao || '?')}: esperando o app fechar'`,
    `$p = ${process.pid}`,
    'for ($i = 0; $i -lt 60 -and (Get-Process -Id $p -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 500 }',
    `$pi = New-Object Diagnostics.ProcessStartInfo '${q(destino)}', '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG="${q(logInst)}"'`,
    '$r = [Diagnostics.Process]::Start($pi); $r.WaitForExit(); Anotar ("instalador terminou: codigo " + $r.ExitCode)',
    // se a instalação falhar, o app volta a abrir (a versão antiga continua funcionando)
    `if ($r.ExitCode -ne 0) { Start-Process '${q(process.execPath)}' -ArgumentList '"${q(__dirname)}"' }`,
  ].join('\r\n'));
  // O Windows (WMI) cria o processo da atualização: assim ele não fecha junto com o app.
  // (Lançado como filho do app, ele morria ao fechar o app; "destacado", o PowerShell nem chegava a rodar.)
  const linha = `powershell.exe -NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File "${script}"`;
  const criado = await new Promise(res => {
    const c = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command',
      `$r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = '${q(linha)}' }; exit [int]$r.ReturnValue`],
      { stdio: 'ignore', windowsHide: true });
    c.on('exit', code => res(code === 0)); c.on('error', () => res(false));
  });
  if (!criado) return { ok: false, erro: 'Não deu para iniciar a instalação. Baixe o instalador no site e abra por cima: suas configurações continuam.' };
  if (topo) await pedir({ c: 'appbar_tirar', v: topo.getNativeWindowHandle().readBigUInt64LE(0).toString() });
  setTimeout(() => app.exit(0), 400);
  return { ok: true };
}

// ================= Barra de menu no topo (estilo macOS) =================
const WM_TOPO = 0x8049;
const TOPO_ALT = 26;
let topo = null, telaCheia = false, vigiaTopo = null, nomeAtivo = '', reservadoEm = 0, barraPid = 0, topoCriadoEm = 0;
const recurso = k => !!(lerConfig().recursos || {})[k];
function criarTopo() {
  if (topo) return;
  topoCriadoEm = Date.now();
  const d = screen.getPrimaryDisplay();
  topo = new BrowserWindow({
    x: d.bounds.x, y: d.bounds.y, width: d.bounds.width, height: TOPO_ALT, minHeight: TOPO_ALT, maxHeight: TOPO_ALT, frame: false, show: false, skipTaskbar: true, resizable: false, movable: false,
    minimizable: false, maximizable: false, focusable: false, alwaysOnTop: true, roundedCorners: false, thickFrame: false, hasShadow: false,
    // transparente (não acrylic): com acrylic o Windows não deixa a janela ter menos de 39 px e a página some
    transparent: true, backgroundColor: '#00000000', title: 'Enhancer WinOS - Topo',
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, backgroundThrottling: false }
  });
  topo.on('page-title-updated', e => e.preventDefault());
  // o Windows às vezes estica a janela ao reservar a faixa; a barra fica sempre com 26 px para não tapar cliques embaixo
  // a janela transparente leva uma borda invisível embaixo que pegaria os cliques: recorta só a faixa da barra
  const recortar = () => { if (topo) topo.setShape([{ x: 0, y: 0, width: topo.getBounds().width, height: TOPO_ALT }]); };
  topo.on('resize', recortar); topo.on('show', recortar);
  topo.loadFile('topo.html');
  topo.once('ready-to-show', () => { topo.showInactive(); reservarTopo(); });
  // o Windows avisa quando um jogo/vídeo entra em tela cheia: a barra some e volta depois
  topo.hookWindowMessage(WM_TOPO, (w, l) => {
    const cod = w.readUInt32LE(0);
    // o aviso do Windows também chega quando a área de trabalho ganha o foco: quem decide é a conferência abaixo
    if (cod === 2) conferirTopo();
    else if (cod === 1) reservarTopo();
    else if (cod === 3 && topo) {
      // clique visto pelo vigia do Dock (coordenadas da janela, em pixels de tela): aperta o botão que está ali
      const v = l.readUInt32LE(0), f = screen.getDisplayMatching(topo.getBounds()).scaleFactor || 1;
      const x = Math.round((v & 0xFFFF) / f), y = Math.round(((v >>> 16) & 0xFFFF) / f);
      // espera a página: se ela mesma recebeu o clique, nada a fazer; se não recebeu, a barra ficou surda:
      // o botão é apertado daqui e a janela é refeita logo depois
      setTimeout(() => {
        if (!topo || topo.isDestroyed()) return;
        topo.webContents.executeJavaScript('window.__clicar ? window.__clicar(' + x + ',' + y + ') : ""').then(r => {
          if (r === 'surda' && Date.now() - topoCriadoEm > 3000) setTimeout(recriarTopo, 1200);
        }).catch(() => {});
      }, 300);
    }
  });
  topo.on('closed', () => { topo = null; clearInterval(vigiaTopo); });
  vigiaTopo = setInterval(conferirTopo, 900);
}
let conferindoTopo = false;
async function conferirTopo() {
  if (!topo || conferindoTopo) return;
  conferindoTopo = true;
  try {
    const r = await pedir({ c: 'janela_ativa' });
    if (!topo || !r) return;
    if (Date.now() - topoCriadoEm < 4000) return;   // barra recém-criada ainda abrindo
    // a barra do Windows reiniciou (o assistente, as otimizações e o Windows fazem isso): a janela da barra de cima
    // continua aparecendo, mas para de receber o mouse. Recriada, volta a clicar.
    if (r.barra) {
      if (barraPid && r.barra !== barraPid) { barraPid = r.barra; setTimeout(recriarTopo, 2500); return; }
      barraPid = r.barra;
    }
    const cheia = !!r.cheia && !/^Enhancer WinOS/.test(r.nome || '');
    // escondida e mostrada de novo, a janela transparente da barra deixa de receber o mouse (nada clicava):
    // ao sair da tela cheia ela é criada de novo, já limpa
    if (cheia !== telaCheia) { telaCheia = cheia; if (cheia) { topo.hide(); return; } recriarTopo(); return; }
    if (!telaCheia && !topo.isVisible()) { recriarTopo(); return; }
    if (telaCheia) return;
    const d = screen.getPrimaryDisplay();
    // a faixa sumiu = a barra do Windows reiniciou e esqueceu a reserva. A janela antiga deixa de receber o mouse
    // depois disso (nada na barra de cima clicava), então a barra de cima é criada de novo.
    if (d.workArea.y <= d.bounds.y && Date.now() - reservadoEm > 5000) { reservadoEm = Date.now(); recriarTopo(); return; }
    if (r.nome && r.nome !== nomeAtivo && !/^Enhancer WinOS - (Topo|Spotlight|Menu|Central|Notifica)/.test(r.nome)) { nomeAtivo = r.nome; topo?.webContents.send('topo:app', nomeAtivo); }
  } finally { conferindoTopo = false; }
}
function reservarTopo() {
  if (!topo) return;
  const d = screen.getPrimaryDisplay(), f = d.scaleFactor;
  const h = topo.getNativeWindowHandle().readBigUInt64LE(0).toString();
  pedir({ c: 'appbar', v: { hwnd: h, x: Math.round(d.bounds.x * f), y: Math.round(d.bounds.y * f), largura: Math.round(d.bounds.width * f), alto: Math.round(TOPO_ALT * f), msg: WM_TOPO } })
    .then(r => {
      if (topo && r && Array.isArray(r.rc)) topo.setBounds({ x: Math.round(r.rc[0] / f), y: Math.round(r.rc[1] / f), width: Math.round((r.rc[2] - r.rc[0]) / f), height: TOPO_ALT });
      setTimeout(() => { if (widgets) { widgets.setBounds(area()); mandarParaTras(widgets); } }, 400);
    });
}
function recriarTopo() {
  if (!topo) return;
  const velho = topo; topo = null; clearInterval(vigiaTopo); vigiaTopo = null;
  try { pedir({ c: 'appbar_tirar', v: velho.getNativeWindowHandle().readBigUInt64LE(0).toString() }); } catch {}
  velho.removeAllListeners('closed');
  velho.destroy();
  telaCheia = false; nomeAtivo = '';
  setTimeout(criarTopo, 300);
}
function fecharTopo() {
  if (!topo) return;
  pedir({ c: 'appbar_tirar', v: topo.getNativeWindowHandle().readBigUInt64LE(0).toString() });
  topo.destroy(); topo = null;
}
ipcMain.on('topo:acao', (_e, a) => {
  switch (a) {
    case 'menu': alternarMenu(); break;
    case 'central': alternarCentral(); break;
    case 'notif': alternarNotif(); break;
    case 'spotlight': alternarSpotlight(); break;
    case 'painel': abrirPainel(); break;
  }
});

// ================= Spotlight (Alt + Espaço) =================
const { globalShortcut } = require('electron');
let spot = null, spotFechadoEm = 0;
function criarSpotlight() {
  const { workArea } = screen.getPrimaryDisplay();
  spot = new BrowserWindow({
    width: 680, height: 420, x: Math.round(workArea.x + (workArea.width - 680) / 2), y: Math.round(workArea.y + workArea.height * 0.18),
    frame: false, show: false, skipTaskbar: true, resizable: false, movable: false, minimizable: false, maximizable: false, alwaysOnTop: true,
    transparent: true, backgroundColor: '#00000000', hasShadow: false, title: 'Enhancer WinOS - Spotlight',
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, backgroundThrottling: false }
  });
  spot.on('page-title-updated', e => e.preventDefault());
  spot.loadFile('spotlight.html');
  spot.on('blur', () => fecharSpotlight());
  spot.on('closed', () => { spot = null; });
}
async function alternarSpotlight() {
  if (!spot) { criarSpotlight(); await new Promise(r => spot.webContents.once('did-finish-load', r)); }
  if (spot.isVisible()) return fecharSpotlight();
  if (Date.now() - spotFechadoEm < 250) return;
  if (!listaApps) await atualizarApps();
  const { workArea } = screen.getPrimaryDisplay();
  spot.setBounds({ x: Math.round(workArea.x + (workArea.width - 680) / 2), y: Math.round(workArea.y + workArea.height * 0.18), width: 680, height: 420 });
  spot.webContents.send('menu:abrir', { lista: listaApps || [], cor: '#' + systemPreferences.getAccentColor().slice(0, 6) });
  spot.show(); spot.moveTop(); spot.focus(); spot.webContents.focus();
}
function fecharSpotlight() {
  if (!spot || !spot.isVisible()) return;
  spotFechadoEm = Date.now(); spot.webContents.send('menu:fechar'); spot.hide();
}
function ligarAtalhoSpotlight(sim) {
  try { globalShortcut.unregister('Alt+Space'); } catch {}
  if (sim) { try { globalShortcut.register('Alt+Space', () => alternarSpotlight()); } catch {} }
}
ipcMain.handle('spot:arquivos', (_e, t) => pedir({ c: 'arquivos', v: String(t || '').slice(0, 80) }));
ipcMain.on('spot:abrir', (_e, tipo, x) => {
  fecharSpotlight();
  if (typeof x !== 'string' || !x) return;
  if (tipo === 'app') rodar('explorer.exe', ['shell:AppsFolder\\' + x]);
  else if (tipo === 'arquivo' && /^[a-z]:\\/i.test(x)) rodar('explorer.exe', [x]);
  else if (tipo === 'pasta-de' && /^[a-z]:\\/i.test(x)) rodar('explorer.exe', ['/select,', x]);
  else if (tipo === 'web') rodar('explorer.exe', ['https://www.google.com/search?q=' + encodeURIComponent(x)]);
  else if (tipo === 'ajuste' && /^ms-settings:[a-z0-9-]*$/i.test(x)) rodar('explorer.exe', [x]);
});
ipcMain.on('spot:fechar', () => fecharSpotlight());
ipcMain.on('spot:copiar', (_e, t) => { require('electron').clipboard.writeText(String(t)); });
ipcMain.on('spot:altura', (_e, h) => { if (spot && h > 60) { const b = spot.getBounds(); spot.setBounds({ ...b, height: Math.min(560, Math.round(h)) }); } });

// ================= Cantos ativos =================
let vigiaCantos = null;
const ACOES_CANTO = { tarefas: [0x5B, 0x09], area: [0x5B, 0x44], notif: null, central: null, menu: null };
function ligarCantos(sim) {
  clearInterval(vigiaCantos); vigiaCantos = null;
  if (!sim) return;
  let canto = null, desde = 0, usado = false;
  vigiaCantos = setInterval(() => {
    if (telaCheia) return;
    const p = screen.getCursorScreenPoint(), b = screen.getDisplayNearestPoint(p).bounds;
    const e = p.x <= b.x + 1, d = p.x >= b.x + b.width - 2, c = p.y <= b.y + 1, bx = p.y >= b.y + b.height - 2;
    const agora = c && e ? 'sup_esq' : c && d ? 'sup_dir' : bx && e ? 'inf_esq' : null;
    if (agora !== canto) { canto = agora; desde = Date.now(); usado = false; return; }
    if (!canto || usado || Date.now() - desde < 280) return;
    usado = true;
    const conf = { sup_esq: 'tarefas', inf_esq: 'area', sup_dir: 'notif', ...(lerConfig().cantos_acoes || {}) };
    const acao = conf[canto];
    if (acao === 'notif') alternarNotif(); else if (acao === 'central') alternarCentral(); else if (acao === 'menu') alternarMenu();
    else if (ACOES_CANTO[acao]) pedir({ c: 'teclas', v: ACOES_CANTO[acao] });
  }, 120);
}

// ================= Pilha de Downloads e Lixeira (botões no fim do Dock) =================
const WM_ENHANCER_PILHA = 0x8048;
let pilha = null, pilhaFechadaEm = 0, pilhaAbertaEm = 0;
const DOWNLOADS = path.join(os.homedir(), 'Downloads');
function criarPilha() {
  pilha = new BrowserWindow({
    width: 420, height: 470, frame: false, show: false, skipTaskbar: true, resizable: false, movable: false, minimizable: false, maximizable: false,
    alwaysOnTop: true, backgroundMaterial: 'acrylic', backgroundColor: '#00000000', title: 'Enhancer WinOS - Pilha',
    webPreferences: { preload: path.join(__dirname, 'preload.js'), contextIsolation: true, nodeIntegration: false, backgroundThrottling: false }
  });
  pilha.on('page-title-updated', e => e.preventDefault());
  pilha.loadFile('pilha.html');
  pilha.hookWindowMessage(WM_ENHANCER_PILHA, w => { if (w.readUInt32LE(0) === 1) rodar('explorer.exe', ['shell:RecycleBinFolder']); else alternarPilha(); });
  pilha.on('blur', () => { if (Date.now() - pilhaAbertaEm > 500) fecharPilha(); });
  pilha.on('closed', () => { pilha = null; });
}
async function itensDownloads() {
  try {
    const nomes = (await fs.promises.readdir(DOWNLOADS)).filter(n => !/^desktop\.ini$/i.test(n) && !n.startsWith('~$') && !/\.(crdownload|part|tmp)$/i.test(n));
    const com = await Promise.all(nomes.map(async n => { try { const s = await fs.promises.stat(path.join(DOWNLOADS, n)); return { n, t: s.mtimeMs, pasta: s.isDirectory() }; } catch { return null; } }));
    const lista = com.filter(Boolean).sort((a, b) => b.t - a.t).slice(0, 15);
    return Promise.all(lista.map(async x => {
      const c = path.join(DOWNLOADS, x.n); let ic = '';
      try { ic = (await app.getFileIcon(c, { size: 'large' })).toDataURL(); } catch {}
      if (/\.(png|jpe?g|gif|webp|bmp)$/i.test(x.n)) ic = 'file:///' + c.replace(/\\/g, '/');
      return { nome: x.n, caminho: c, ic, pasta: x.pasta };
    }));
  } catch { return []; }
}
async function alternarPilha() {
  if (!pilha) { criarPilha(); await new Promise(r => pilha.webContents.once('did-finish-load', r)); }
  if (pilha.isVisible()) return fecharPilha();
  if (Date.now() - pilhaFechadaEm < 350) return;
  const p = screen.getCursorScreenPoint(), { workArea } = screen.getDisplayNearestPoint(p);
  const x = Math.max(workArea.x + 8, Math.min(p.x - 210, workArea.x + workArea.width - 428));
  pilha.setBounds({ x, y: workArea.y + workArea.height - 470 - 8, width: 420, height: 470 });
  pilha.webContents.send('menu:abrir', { itens: await itensDownloads(), cor: '#' + systemPreferences.getAccentColor().slice(0, 6) });
  pilhaAbertaEm = Date.now(); pilha.show(); pilha.moveTop(); pilha.focus();
}
function fecharPilha() { if (!pilha || !pilha.isVisible()) return; pilhaFechadaEm = Date.now(); pilha.hide(); }
ipcMain.on('pilha:abrir', (_e, c) => {
  fecharPilha();
  if (c === 'pasta') rodar('explorer.exe', [DOWNLOADS]);
  else if (typeof c === 'string' && path.dirname(c).toLowerCase() === DOWNLOADS.toLowerCase()) rodar('explorer.exe', [c]);
});

// ================= Liga/desliga as janelas conforme a configuração =================
function iniciarJanelas() {
  if (!widgets && lerConfig().widgets !== false) criarWidgets();
  if (menuLigado() && !menu) criarMenu();
  if (centralLigada()) { if (!central) criarCentral(); if (!notif) criarNotif(); }
  aplicarRecursos();
}
function aplicarRecursos() {
  if (!lerConfig().assistente_feito) return;
  if (recurso('topo')) criarTopo(); else fecharTopo();
  ligarAtalhoSpotlight(recurso('spotlight'));
  ligarCantos(recurso('cantos'));
  const b = lerJson(CONFIG_BARRA, {});
  // 0.6.5: os blocos de Downloads e Lixeira saíram do Dock (andavam pela tela com a lupa); quem tinha ligado fica sem eles
  if (b.pilhas) { b.pilhas = false; try { fs.writeFileSync(CONFIG_BARRA, JSON.stringify(b, null, 2)); } catch {} }
  if (pilha) { pilha.destroy(); pilha = null; }
}
ipcMain.handle('recursos:salvar', (_e, m) => {
  const c = lerConfig(); const recs = { ...(c.recursos || {}) };
  for (const k of ['topo', 'spotlight', 'cantos', 'bloqueio']) if (k in m) recs[k] = !!m[k];
  salvarApp({ recursos: recs, ...(m.cantos_acoes ? { cantos_acoes: m.cantos_acoes } : {}) });
  aplicarRecursos();
  return recs;
});
ipcMain.on('assistente:abrir', () => abrirAssistente());

app.on('window-all-closed', () => { if (!aplicando) app.quit(); });
let saindo = false;
app.on('will-quit', e => {
  try { globalShortcut.unregisterAll(); } catch {}
  if (topo && !saindo) {   // devolve o espaço do topo da tela antes de fechar
    e.preventDefault(); saindo = true;
    pedir({ c: 'appbar_tirar', v: topo.getNativeWindowHandle().readBigUInt64LE(0).toString() }).finally(() => { try { ajudante?.kill(); } catch {} app.exit(0); });
    return;
  }
  try { ajudante?.kill(); } catch {}
});
