; Enhancer WinOS - instalador (Inno Setup)
#define Versao "0.5.1"
#define Raiz ".."

[Setup]
AppId={{6B3F1E7A-2C4D-4E8F-9A10-ENHANCERWINOS}
AppName=Enhancer WinOS
AppVersion={#Versao}
AppPublisher=Xerife Tech
DefaultDirName={localappdata}\Programs\Enhancer WinOS
DefaultGroupName=Enhancer WinOS
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir={#Raiz}\dist
OutputBaseFilename=Enhancer-WinOS-{#Versao}-Instalador
SetupIconFile={#Raiz}\app\icone.ico
UninstallDisplayIcon={app}\app\icone.ico
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
MinVersion=10.0.22000
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=no

[Languages]
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Messages]
pt.SelectTasksLabel2=Escolha o que o Enhancer WinOS vai mudar no seu Windows. Tudo pode ser alterado depois no painel e desfeito com um clique.

[Tasks]
Name: "barra"; Description: "Barra de tarefas estilo Dock (lupa ao passar o mouse, vidro e animações)"; GroupDescription: "Barra de tarefas:"
Name: "barra\visao"; Description: "Esconder o botão Visão de Tarefas"; GroupDescription: "Barra de tarefas:"; Flags: unchecked
Name: "menu"; Description: "Menu Iniciar novo em tela cheia, com apps por categoria (botão Iniciar e tecla Windows)"; GroupDescription: "Menu Iniciar e central:"
Name: "central"; Description: "Central de controle e Central de notificações novas (Wi-Fi, som, música, notificações e calendário; bandeja, relógio, Win+A e Win+N)"; GroupDescription: "Menu Iniciar e central:"
Name: "tema"; Description: "Modo escuro e transparência"; GroupDescription: "Aparência:"
Name: "fundo"; Description: "Plano de fundo gamer do Enhancer (16 fundos 4K para escolher no painel)"; GroupDescription: "Aparência:"
Name: "widgets"; Description: "Widgets na área de trabalho (hora, clima, cotações e outros; dá para adicionar mais no painel)"; GroupDescription: "Widgets:"
Name: "iniciar"; Description: "Iniciar junto com o Windows"; GroupDescription: "Outros:"
Name: "atalho"; Description: "Atalho do painel na área de trabalho"; GroupDescription: "Outros:"; Flags: unchecked

[Files]
Source: "{#Raiz}\barra\target\release\enhancer-barra.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
; cada versão do módulo tem um nome próprio (a anterior pode estar em uso pela barra)
Source: "{#Raiz}\barra\target\release\enhancer_barra.dll"; DestDir: "{app}\bin"; DestName: "enhancer_barra_{#Versao}.dll"; Flags: ignoreversion
Source: "{#Raiz}\app\main.js"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\preload.js"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\package.json"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\widgets.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\painel.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\menu.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\apps.ps1"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\central.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\central.ps1"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\notificacoes.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\aparencia-central.js"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\tras.ps1"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\fundo.ps1"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\icone.ico"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\icone.png"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\node_modules\electron\dist\*"; DestDir: "{app}\app\node_modules\electron\dist"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Raiz}\fundos\*.png"; DestDir: "{app}\fundos"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#Raiz}\fundos\*.jpg"; DestDir: "{app}\fundos"; Flags: ignoreversion
Source: "{#Raiz}\aplicar.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Raiz}\restaurar.ps1"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{app}\bin\enhancer_barra_*.dll"

[Icons]
Name: "{group}\Enhancer WinOS"; Filename: "{app}\app\node_modules\electron\dist\electron.exe"; Parameters: """{app}\app"" --painel"; IconFilename: "{app}\app\icone.ico"; Comment: "Configurações do Enhancer WinOS"
Name: "{group}\Voltar ao Windows original"; Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File ""{app}\restaurar.ps1"""; IconFilename: "{app}\app\icone.ico"
Name: "{autodesktop}\Enhancer WinOS"; Filename: "{app}\app\node_modules\electron\dist\electron.exe"; Parameters: """{app}\app"" --painel"; IconFilename: "{app}\app\icone.ico"; Tasks: atalho

[Run]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File ""{app}\aplicar.ps1"" {code:Opcoes}"; StatusMsg: "Aplicando o visual no Windows..."; Flags: runhidden waituntilterminated
Filename: "{app}\app\node_modules\electron\dist\electron.exe"; Parameters: """{app}\app"" --painel"; Description: "Abrir o painel do Enhancer WinOS"; Flags: postinstall nowait skipifsilent

[UninstallRun]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File ""{app}\restaurar.ps1"""; RunOnceId: "Restaurar"; Flags: runhidden waituntilterminated

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
Type: filesandordirs; Name: "{userappdata}\Enhancer WinOS"

[Code]
function Opcoes(P: String): String;
begin
  Result := '';
  if not WizardIsTaskSelected('barra') then Result := Result + ' -SemBarra';
  if WizardIsTaskSelected('barra\visao') then Result := Result + ' -EsconderVisao';
  if not WizardIsTaskSelected('tema') then Result := Result + ' -SemTema';
  if not WizardIsTaskSelected('fundo') then Result := Result + ' -SemFundo';
  if not WizardIsTaskSelected('widgets') then Result := Result + ' -SemWidgets';
  if not WizardIsTaskSelected('iniciar') then Result := Result + ' -SemIniciar';
  if not WizardIsTaskSelected('menu') then Result := Result + ' -SemMenu';
  if not WizardIsTaskSelected('central') then Result := Result + ' -SemCentral';
end;
