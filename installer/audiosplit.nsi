; Installateur Windows d'AudioSplit (NSIS 3, Unicode).
;
; Construit par installer/build.ps1, ou directement :
;   makensis installer\audiosplit.nsi
;
; L'utilisateur choisit la page « Dossier de destination » (MUI_PAGE_DIRECTORY)
; pour installer AudioSplit où il veut. Installation par utilisateur courant :
; aucun droit administrateur n'est demandé.
; Le script doit rester enregistré en UTF-8 (avec BOM) pour les accents.

Unicode true

!include "MUI2.nsh"
!include "LogicLib.nsh"
!include "FileFunc.nsh"

!define APP_NAME "AudioSplit"
!define APP_VERSION "2.1.0"
!define APP_PUBLISHER "Warfare01"
!define APP_EXE "audiosplit.exe"
!define APP_URL "https://github.com/Warfare01/AudioSplit"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AudioSplit"

Name "${APP_NAME} ${APP_VERSION}"
BrandingText "${APP_NAME} ${APP_VERSION} — licence GNU GPL v3"
OutFile "..\dist\AudioSplit-${APP_VERSION}-setup.exe"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${UNINST_KEY}" "InstallLocation"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "2.1.0.0"
VIAddVersionKey "ProductName" "${APP_NAME}"
VIAddVersionKey "FileDescription" "Installateur d'AudioSplit"
VIAddVersionKey "CompanyName" "${APP_PUBLISHER}"
VIAddVersionKey "FileVersion" "${APP_VERSION}"
VIAddVersionKey "ProductVersion" "${APP_VERSION}"
VIAddVersionKey "LegalCopyright" "${APP_PUBLISHER} — licence GNU GPL v3"
VIAddVersionKey "OriginalFilename" "AudioSplit-${APP_VERSION}-setup.exe"

; ---------------------------------------------------------------------------
; Pages de l'assistant
; ---------------------------------------------------------------------------

!define MUI_ICON "..\assets\icon.ico"
!define MUI_UNICON "..\assets\icon.ico"
!define MUI_ABORTWARNING
!define MUI_ABORTWARNING_TEXT "Voulez-vous vraiment annuler l'installation d'AudioSplit ?"

!define MUI_WELCOMEPAGE_TITLE "Bienvenue dans l'installation d'AudioSplit ${APP_VERSION}"
!define MUI_WELCOMEPAGE_TEXT "Cet assistant va installer AudioSplit sur votre ordinateur.$\r$\n$\r$\nAudioSplit envoie le son et le micro de chaque application Windows 11 vers l'appareil audio de votre choix, règle le volume de chaque application et mémorise vos combinaisons dans des profils.$\r$\n$\r$\nVous pourrez choisir le dossier d'installation à l'étape suivante. Aucun droit administrateur n'est nécessaire.$\r$\n$\r$\nCliquez sur Suivant pour continuer."

!insertmacro MUI_PAGE_WELCOME

!define MUI_LICENSEPAGE_TEXT_TOP "AudioSplit est un logiciel libre, publié sous licence GNU GPL v3. Lisez la licence avant d'installer le logiciel."
!define MUI_LICENSEPAGE_TEXT_BOTTOM "Si vous acceptez les termes de la licence, cliquez sur J'accepte pour continuer l'installation."
!insertmacro MUI_PAGE_LICENSE "..\LICENSE"

; Page « Dossier de destination » : l'utilisateur choisit le dossier avec
; Parcourir… (autre dossier, autre disque). ValidateDir vérifie que le dossier
; est accessible en écriture avant de quitter la page.
!define MUI_DIRECTORYPAGE_TEXT_TOP "Choisissez le dossier dans lequel AudioSplit sera installé. Cliquez sur Parcourir… pour choisir un autre dossier ou un autre disque accessible en écriture."
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE ValidateDir
!insertmacro MUI_PAGE_DIRECTORY

!insertmacro MUI_PAGE_INSTFILES

!define MUI_FINISHPAGE_TITLE "AudioSplit ${APP_VERSION} est installé"
!define MUI_FINISHPAGE_TEXT "AudioSplit est installé dans :$\r$\n$INSTDIR$\r$\n$\r$\nUn raccourci a été créé dans le menu Démarrer. Pour désinstaller AudioSplit, utilisez Paramètres > Applications, ou le raccourci « Désinstaller AudioSplit » du menu Démarrer.$\r$\n$\r$\nPar défaut, fermer la fenêtre d'AudioSplit ne quitte pas l'application : elle reste active dans la zone de notification. L'onglet Paramètres permet de changer le thème, le lancement avec Windows et ce comportement."
!define MUI_FINISHPAGE_RUN "$INSTDIR\audiosplit.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Lancer AudioSplit maintenant"
!define MUI_FINISHPAGE_LINK "Page du projet sur GitHub"
!define MUI_FINISHPAGE_LINK_LOCATION "${APP_URL}"
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "French"

; ---------------------------------------------------------------------------
; Initialisation
; ---------------------------------------------------------------------------

Function ValidateDir
  ; Test d'écriture réel dans le dossier choisi. Appelé quand l'utilisateur
  ; clique sur Suivant ou Installer : en cas d'échec (dossier protégé comme
  ; C:\Program Files sans droits administrateur), on reste sur la page pour
  ; lui laisser choisir un autre dossier.
  ClearErrors
  CreateDirectory "$INSTDIR"
  ClearErrors
  FileOpen $0 "$INSTDIR\.audiosplit-test.tmp" w
  IfErrors no_write
  FileClose $0
  Delete "$INSTDIR\.audiosplit-test.tmp"
  Return
no_write:
  MessageBox MB_OK|MB_ICONEXCLAMATION "Impossible d'écrire dans ce dossier :$\r$\n$INSTDIR$\r$\n$\r$\nVérifiez qu'il est accessible en écriture, ou choisissez un autre dossier (par exemple dans votre dossier personnel ou sur un autre disque)."
  Abort
FunctionEnd

Function .onInit
  ; Registre 64 bits : l'entrée de désinstallation est ainsi visible par
  ; Paramètres > Applications et par les outils 64 bits.
  SetRegView 64

  ; Prévenir sur Windows 10 : le routage par application demande Windows 11.
  ReadRegStr $0 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentBuild"
  ${If} $0 != ""
  ${AndIf} $0 < 22000
    MessageBox MB_OK|MB_ICONEXCLAMATION "AudioSplit est prévu pour Windows 11 (build 22000 ou plus récent).$\r$\n$\r$\nSur cette version de Windows, seuls les appareils par défaut pourront être changés."
  ${EndIf}
FunctionEnd

; ---------------------------------------------------------------------------
; Installation
; ---------------------------------------------------------------------------

Section "AudioSplit (obligatoire)" SecMain
  SectionIn RO

  ; Dernier contrôle avant toute écriture (registre, raccourcis) : en mode
  ; silencieux la page du dossier n'est pas affichée, donc ValidateDir n'est
  ; pas appelé. Si le dossier n'est pas accessible en écriture, on quitte avec
  ; le code d'erreur 2 sans rien créer.
  ClearErrors
  CreateDirectory "$INSTDIR"
  ClearErrors
  FileOpen $0 "$INSTDIR\.audiosplit-test.tmp" w
  IfErrors write_failed
  FileClose $0
  Delete "$INSTDIR\.audiosplit-test.tmp"
  Goto write_ok
write_failed:
  ${If} ${Silent}
    SetErrorLevel 2
    Quit
  ${EndIf}
  MessageBox MB_OK|MB_ICONSTOP "Impossible d'écrire dans le dossier :$\r$\n$INSTDIR$\r$\n$\r$\nChoisissez un autre dossier (par exemple dans votre dossier personnel ou sur un autre disque). Aucun fichier n'a été installé."
  Abort
write_ok:

  ; Si AudioSplit tourne déjà, l'arrêter pour pouvoir remplacer l'exécutable.
  nsExec::ExecToLog '"$SYSDIR\taskkill.exe" /IM ${APP_EXE} /F'
  Pop $0

  SetOutPath "$INSTDIR"
  SetOverwrite on
  File "..\target\release\${APP_EXE}"
  File "..\LICENSE"
  File "..\README.md"
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Menu Démarrer (utilisateur courant).
  CreateDirectory "$SMPROGRAMS\AudioSplit"
  CreateShortcut "$SMPROGRAMS\AudioSplit\AudioSplit.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\AudioSplit\Lire le README.lnk" "$WINDIR\notepad.exe" '"$INSTDIR\README.md"' "$INSTDIR\${APP_EXE}" 0
  CreateShortcut "$SMPROGRAMS\AudioSplit\Désinstaller AudioSplit.lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\uninstall.exe" 0

  ; Entrée « Applications installées » de Windows (Paramètres > Applications).
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${APP_EXE}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" '"$INSTDIR\uninstall.exe" /S'
  WriteRegStr HKCU "${UNINST_KEY}" "URLInfoAbout" "${APP_URL}"
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  IntFmt $0 "0x%08X" $0
  WriteRegDWORD HKCU "${UNINST_KEY}" "EstimatedSize" "$0"
SectionEnd

Section "Raccourci sur le Bureau" SecDesktop
  CreateShortcut "$DESKTOP\AudioSplit.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_EXE}" 0
SectionEnd

; ---------------------------------------------------------------------------
; Désinstallation
; ---------------------------------------------------------------------------

Function un.onInit
  SetRegView 64
FunctionEnd

Section "Uninstall"
  ; Arrêter AudioSplit s'il tourne encore.
  nsExec::ExecToLog '"$SYSDIR\taskkill.exe" /IM ${APP_EXE} /F'
  Pop $0

  ; Supprimer uniquement les fichiers installés. RMDir (sans /r) ne supprime
  ; le dossier que s'il est vide : les fichiers personnels de l'utilisateur
  ; sont conservés si le dossier d'installation avait été choisi ailleurs.
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$SMPROGRAMS\AudioSplit\AudioSplit.lnk"
  Delete "$SMPROGRAMS\AudioSplit\Lire le README.lnk"
  Delete "$SMPROGRAMS\AudioSplit\Désinstaller AudioSplit.lnk"
  RMDir "$SMPROGRAMS\AudioSplit"

  Delete "$DESKTOP\AudioSplit.lnk"
  DeleteRegKey HKCU "${UNINST_KEY}"

  ; Retirer aussi le lancement automatique éventuel (onglet Paramètres).
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "AudioSplit"

  ; Proposer de supprimer les profils et réglages (en mode silencieux, ils
  ; sont conservés).
  ${IfNot} ${Silent}
    MessageBox MB_YESNO|MB_ICONQUESTION "Supprimer aussi vos profils et réglages AudioSplit ?$\r$\n$\r$\nOui : le dossier %APPDATA%\AudioSplit est supprimé.$\r$\nNon : il est conservé pour une prochaine installation." IDNO keep_settings
    RMDir /r "$APPDATA\AudioSplit"
  ${EndIf}
  keep_settings:
SectionEnd
