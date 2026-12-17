; Enhancer WinOS - instalador (Inno Setup)
#define Versao "0.6.2"
#define Raiz ".."
#define Carimbo GetDateTimeString('yyyymmddhhnnss', '', '')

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

[Tasks]
Name: "atalho"; Description: "Atalho do painel na área de trabalho"; Flags: unchecked

[Files]
Source: "{#Raiz}\barra\target\release\enhancer-barra.exe"; DestDir: "{app}\bin"; Flags: ignoreversion
; cada versão do módulo tem um nome próprio (a anterior pode estar em uso pela barra)
Source: "{#Raiz}\barra\target\release\enhancer_barra.dll"; DestDir: "{app}\bin"; DestName: "enhancer_barra_{#Versao}_{#Carimbo}.dll"; Flags: ignoreversion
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
Source: "{#Raiz}\app\assistente.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\catalogo.js"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\topo.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\spotlight.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\pilha.html"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\icone.png"; DestDir: "{app}\app"; Flags: ignoreversion
Source: "{#Raiz}\app\node_modules\electron\dist\*"; DestDir: "{app}\app\node_modules\electron\dist"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#Raiz}\fundos\*.png"; DestDir: "{app}\fundos"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#Raiz}\fundos\*.jpg"; DestDir: "{app}\fundos"; Flags: ignoreversion
Source: "{#Raiz}\aplicar.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Raiz}\restaurar.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Raiz}\otimizar.ps1"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Raiz}\pos-instalar.ps1"; DestDir: "{app}"; Flags: ignoreversion

[InstallDelete]
Type: files; Name: "{app}\bin\enhancer_barra_*.dll"

[Icons]
Name: "{group}\Enhancer WinOS"; Filename: "{app}\app\node_modules\electron\dist\electron.exe"; Parameters: """{app}\app"" --painel"; IconFilename: "{app}\app\icone.ico"; Comment: "Configurações do Enhancer WinOS"
Name: "{group}\Voltar ao Windows original"; Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File ""{app}\restaurar.ps1"""; IconFilename: "{app}\app\icone.ico"
Name: "{autodesktop}\Enhancer WinOS"; Filename: "{app}\app\node_modules\electron\dist\electron.exe"; Parameters: """{app}\app"" --painel"; IconFilename: "{app}\app\icone.ico"; Tasks: atalho

[Run]
; numa atualização a barra recebe o módulo novo; na primeira vez não muda nada
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File ""{app}\pos-instalar.ps1"" -Atual enhancer_barra_{#Versao}_{#Carimbo}.dll"; StatusMsg: "Preparando o Enhancer WinOS..."; Flags: runhidden waituntilterminated
; abre o app: na primeira vez mostra o assistente; depois de atualizar mostra as Novidades
Filename: "{app}\app\node_modules\electron\dist\electron.exe"; Parameters: """{app}\app"""; Flags: nowait
[UninstallRun]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File ""{app}\restaurar.ps1"""; RunOnceId: "Restaurar"; Flags: runhidden waituntilterminated

[UninstallDelete]
Type: filesandordirs; Name: "{app}"
Type: filesandordirs; Name: "{userappdata}\Enhancer WinOS"

[Code]
// antes de copiar os arquivos: fecha o app (com calma, para ele devolver o espaço da barra do topo) e o vigia da barra
function PrepareToInstall(var NeedsRestart: Boolean): String;
var R: Integer; El: String;
begin
  El := ExpandConstant('{app}\app\node_modules\electron\dist\electron.exe');
  if FileExists(El) then begin
    // sem esperar: se o app não estava aberto, este próprio processo viraria o app (versões antigas) e a instalação travaria
    Exec(El, '"' + ExpandConstant('{app}\app') + '" --sair', '', SW_HIDE, ewNoWait, R);
    Sleep(3000);
  end;
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM enhancer-barra.exe', '', SW_HIDE, ewWaitUntilTerminated, R);
  Exec('powershell.exe', '-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -Command "Get-Process electron -ErrorAction SilentlyContinue | Where-Object { $_.Path -like ''' + ExpandConstant('{app}') + '*'' } | Stop-Process -Force"', '', SW_HIDE, ewWaitUntilTerminated, R);
  Sleep(600);
  Result := '';
end;