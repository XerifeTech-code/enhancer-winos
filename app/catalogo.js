// Enhancer WinOS - catálogo compartilhado (assistente e painel): temas, recursos e programas
(function (g) {
  // Cada tema muda de uma vez: plano de fundo, vidro do Dock, widgets, menu e central
  const TEMAS = [
    { id: 'neon', nome: 'Neon Gamer', sub: 'Preto com neon, Dock escuro', fundo: 'gamer-guerreiro-cyberpunk', destaque: '#22d3ee',
      barra: { vidro: 'cor', cor_vidro: '#111111', transparencia: 0.55 }, widgets: 'escuro', menu: 'escuro',
      central: { estilo: 'escuro', efeito: 'acrilico', tom: '#07070c', opac: 68, blocos: 7, borda: 8 } },
    { id: 'synthwave', nome: 'Synthwave', sub: 'Cidade neon, roxo e rosa', fundo: 'cidade-synthwave', destaque: '#f472b6',
      barra: { vidro: 'cor', cor_vidro: '#a21caf', transparencia: 0.6 }, widgets: 'colorido', menu: 'escuro',
      central: { estilo: 'colorido', efeito: 'acrilico', tom: '#3b0764', opac: 48, blocos: 10, borda: 14 } },
    { id: 'astronauta', nome: 'Astronauta', sub: 'Espaço profundo, vidro azul', fundo: 'gamer-astronauta-visor', destaque: '#60a5fa',
      barra: { vidro: 'cor', cor_vidro: '#1e1b4b', transparencia: 0.6 }, widgets: 'vidro', menu: 'desfocado',
      central: { estilo: 'vidro', efeito: 'acrilico', tom: '#1e1b4b', opac: 30, blocos: 9, borda: 10 } },
    { id: 'mecha', nome: 'Mecha Verde', sub: 'Robô gigante, neon verde', fundo: 'gamer-robo-mecha-verde', destaque: '#4ade80',
      barra: { vidro: 'cor', cor_vidro: '#14532d', transparencia: 0.55 }, widgets: 'vidro', menu: 'desfocado',
      central: { estilo: 'vidro', efeito: 'acrilico', tom: '#042f2e', opac: 40, blocos: 9, borda: 10 } },
    { id: 'samurai', nome: 'Samurai Vermelho', sub: 'Cyber samurai, vermelho intenso', fundo: 'gamer-samurai-cyber', destaque: '#f43f5e',
      barra: { vidro: 'cor', cor_vidro: '#e11d48', transparencia: 0.65 }, widgets: 'escuro', menu: 'escuro',
      central: { estilo: 'escuro', efeito: 'acrilico', tom: '#3f0d12', opac: 55, blocos: 8, borda: 10 } },
    { id: 'cristal', nome: 'Cristal', sub: 'Vidro claro, estilo Mac', fundo: 'fita-vidro-3d', destaque: '#a78bfa',
      barra: { vidro: 'windows', cor_vidro: '#6d28d9', transparencia: 0.6 }, widgets: 'vidro', menu: 'vidro',
      central: { estilo: 'mica', efeito: 'mica', tom: '#0d0f1c', opac: 12, blocos: 8, borda: 9 } },
  ];

  // Recursos do visual (o que entra no Windows). novo = versão em que apareceu (para o "Novidades")
  const RECURSOS = [
    { id: 'dock', ic: '&#xE90E;', nome: 'Barra de tarefas estilo Dock', desc: 'Lupa nos ícones, vidro e animações na barra original do Windows.', padrao: true, desde: '0.2' },
    { id: 'menu', ic: '&#xE8FC;', nome: 'Menu Iniciar em tela cheia', desc: 'Tela de apps estilo Launchpad, com busca e pastas por categoria.', padrao: true, desde: '0.3' },
    { id: 'central', ic: '&#xE9E9;', nome: 'Central de controle e notificações', desc: 'Wi‑Fi, som, brilho, música, notificações e calendário em painéis de vidro.', padrao: true, desde: '0.4' },
    { id: 'widgets', ic: '&#xE9CA;', nome: 'Widgets na área de trabalho', desc: 'Hora, clima, cotações, bateria dos fones e muito mais ao lado da tela.', padrao: true, desde: '0.2' },
    { id: 'tema_escuro', ic: '&#xE708;', nome: 'Modo escuro e transparência', desc: 'O vidro do Windows precisa da transparência ligada.', padrao: true, desde: '0.2' },
    { id: 'topo', ic: '&#xE8A1;', nome: 'Barra de menu no topo', desc: 'Faixa fina no alto com o app aberto, relógio, Wi‑Fi e bateria, como no Mac.', padrao: true, desde: '0.6' },
    { id: 'spotlight', ic: '&#xE721;', nome: 'Spotlight (Alt + Espaço)', desc: 'Busca no meio da tela: apps, arquivos, contas e conversões.', padrao: true, desde: '0.6' },
    { id: 'cantos', ic: '&#xE740;', nome: 'Cantos ativos', desc: 'Encoste o mouse no canto: alto esquerdo mostra as janelas, baixo esquerdo a área de trabalho.', padrao: false, desde: '0.6' },
    { id: 'pilhas', ic: '&#xE896;', nome: 'Downloads e Lixeira no Dock', desc: 'A pasta Downloads abre em leque e a lixeira fica no fim do Dock.', padrao: true, desde: '0.6' },
    { id: 'bloqueio', ic: '&#xE72E;', nome: 'Tela de bloqueio com o tema', desc: 'Usa o mesmo plano de fundo na tela de bloqueio.', padrao: true, desde: '0.6' },
    { id: 'iniciar', ic: '&#xE7E8;', nome: 'Iniciar junto com o Windows', desc: 'O visual volta sozinho toda vez que você liga o PC.', padrao: true, desde: '0.2' },
  ];

  // Programas instalados pelo winget (gerenciador oficial do Windows), sem propaganda junto
  const PROGRAMAS = [
    { id: 'QL-Win.QuickLook', nome: 'QuickLook', desc: 'Aperte Espaço num arquivo e veja sem abrir, igual ao Mac', cor: '#0ea5e9', ic: '&#xE7B3;', padrao: true, grupo: 'Estilo Mac' },
    { id: 'LocalSend.LocalSend', nome: 'LocalSend', desc: 'Manda arquivos para o celular pelo Wi‑Fi, como o AirDrop', cor: '#14b8a6', ic: '&#xE8C8;', padrao: true, grupo: 'Estilo Mac' },
    { id: 'Microsoft.PowerToys', nome: 'PowerToys', desc: 'Ferramentas extras da Microsoft: layouts de janela, seletor de cor e mais', cor: '#6366f1', ic: '&#xE90F;', padrao: false, grupo: 'Estilo Mac' },
    { id: 'Google.Chrome', nome: 'Google Chrome', desc: 'Navegador do Google', cor: '#22c55e', ic: '&#xE774;', padrao: false, grupo: 'Essenciais' },
    { id: 'Mozilla.Firefox', nome: 'Firefox', desc: 'Navegador focado em privacidade', cor: '#f97316', ic: '&#xE774;', padrao: false, grupo: 'Essenciais' },
    { id: '7zip.7zip', nome: '7-Zip', desc: 'Abre e cria arquivos .zip, .rar e .7z', cor: '#64748b', ic: '&#xE8B7;', padrao: false, grupo: 'Essenciais' },
    { id: 'VideoLAN.VLC', nome: 'VLC', desc: 'Toca qualquer vídeo ou música', cor: '#f97316', ic: '&#xE714;', padrao: false, grupo: 'Essenciais' },
    { id: 'voidtools.Everything', nome: 'Everything', desc: 'Acha qualquer arquivo do PC na hora', cor: '#f59e0b', ic: '&#xE721;', padrao: false, grupo: 'Essenciais' },
    { id: 'Notepad++.Notepad++', nome: 'Notepad++', desc: 'Bloco de notas turbinado', cor: '#16a34a', ic: '&#xE70B;', padrao: false, grupo: 'Essenciais' },
    { id: 'Valve.Steam', nome: 'Steam', desc: 'Loja e biblioteca de jogos', cor: '#1e3a8a', ic: '&#xE7FC;', padrao: false, grupo: 'Jogos' },
    { id: 'EpicGames.EpicGamesLauncher', nome: 'Epic Games', desc: 'Jogos grátis toda semana', cor: '#334155', ic: '&#xE7FC;', padrao: false, grupo: 'Jogos' },
    { id: 'Discord.Discord', nome: 'Discord', desc: 'Conversa por voz e texto com amigos', cor: '#5865f2', ic: '&#xE8BD;', padrao: false, grupo: 'Jogos' },
    { id: 'OBSProject.OBSStudio', nome: 'OBS Studio', desc: 'Grava a tela e faz lives', cor: '#475569', ic: '&#xE714;', padrao: false, grupo: 'Criadores' },
    { id: 'ShareX.ShareX', nome: 'ShareX', desc: 'Prints e gravações rápidas da tela', cor: '#0284c7', ic: '&#xE7A8;', padrao: false, grupo: 'Criadores' },
    { id: 'Spotify.Spotify', nome: 'Spotify', desc: 'Música e podcasts', cor: '#1db954', ic: '&#xE8D6;', padrao: false, grupo: 'Criadores' },
  ];
  g.ENH_CATALOGO = { TEMAS, RECURSOS, PROGRAMAS };
  if (typeof module !== 'undefined') module.exports = g.ENH_CATALOGO;
})(typeof window !== 'undefined' ? window : globalThis);
