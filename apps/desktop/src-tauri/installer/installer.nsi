; Raya's installer: Tauri's NSIS template (tauri-cli 2.13.1, kept next to this file as
; installer.tauri-2.13.1.nsi) with one-click pages in Raya's colors. What changed:
;   - no welcome, folder or finish wizard pages: it installs in the user's folder right away;
;   - the install page is a small dark window (logo, title, mint progress bar);
;   - a dark "Raya is ready" page with an "Open Raya" button;
;   - a desktop shortcut is always made (the old finish page offered it, checked);
;   - a QuietUninstallString, so that a silent uninstall asks nothing.
; In-app updates (passive mode) show the same dark install page and close by themselves.
; When updating Tauri, compare its new template with installer.tauri-2.13.1.nsi.
Target {{installer_target}}
Unicode {{unicode}}
ManifestDPIAware true
; Add in `dpiAwareness` `PerMonitorV2` to manifest for Windows 10 1607+ (note this should not affect lower versions since they should be able to ignore this and pick up `dpiAware` `true` set by `ManifestDPIAware true`)
; Currently undocumented on NSIS's website but is in the Docs folder of source tree, see
; https://github.com/kichik/nsis/blob/5fc0b87b819a9eec006df4967d08e522ddd651c9/Docs/src/attributes.but#L286-L300
; https://github.com/tauri-apps/tauri/pull/10106
ManifestDPIAwareness PerMonitorV2

!if "{{compression}}" == "none"
  SetCompress off
!else
  ; Set the compression algorithm. We default to LZMA.
  SetCompressor /SOLID "{{compression}}"
!endif

; Keep above !include to stay ahead of any plugin command
; see https://github.com/tauri-apps/tauri/pull/15422#discussion_r3289239624
{{#if signed_plugins_path}}
!addplugindir "{{signed_plugins_path}}"
{{else}}
{{#each additional_plugins_paths}}
!addplugindir "{{this}}"
{{/each}}
{{/if}}

!include MUI2.nsh
!include FileFunc.nsh
!include x64.nsh
!include WordFunc.nsh
!include "FileAssociation.nsh"
!include "Win\COM.nsh"
!include "Win\Propkey.nsh"
!include "Win\RestartManager.nsh"
!include "StrFunc.nsh"
${StrCase}
${StrLoc}

; The tauri directory, i.e. the one holding `tauri.conf.json`. Defined here
; rather than with the other defines below because the installer hooks are
; included on the next line and a hook can only use what is already defined,
; and pointing at a file kept next to the config is what a hook needs it for:
;   !define MUI_UNICON "${TAURIDIR}\nsis\uninstall.ico"
{{#if tauri_dir}}
!define TAURIDIR "{{tauri_dir}}"
{{/if}}

{{#if installer_hooks}}
!include "{{installer_hooks}}"
{{/if}}

!define MANUFACTURER "{{manufacturer}}"
!define PRODUCTNAME "{{product_name}}"
!define VERSION "{{version}}"
!define VERSIONWITHBUILD "{{version_with_build}}"
!define HOMEPAGE "{{homepage}}"
!define INSTALLMODE "{{install_mode}}"
!define LICENSE "{{license}}"
!define INSTALLERICON "{{installer_icon}}"
!define SIDEBARIMAGE "{{sidebar_image}}"
!define HEADERIMAGE "{{header_image}}"
!define UNINSTALLERICON "{{uninstaller_icon}}"
!define UNINSTALLERHEADERIMAGE "{{uninstaller_header_image}}"
!define MAINBINARYNAME "{{main_binary_name}}"
!define MAINBINARYSRCPATH "{{main_binary_path}}"
!define BUNDLEID "{{bundle_id}}"
!define COPYRIGHT "{{copyright}}"
!define OUTFILE "{{out_file}}"
!define ARCH "{{arch}}"
!define ALLOWDOWNGRADES "{{allow_downgrades}}"
!define DISPLAYLANGUAGESELECTOR "{{display_language_selector}}"
!define INSTALLWEBVIEW2MODE "{{install_webview2_mode}}"
!define WEBVIEW2INSTALLERARGS "{{webview2_installer_args}}"
!define WEBVIEW2BOOTSTRAPPERPATH "{{webview2_bootstrapper_path}}"
!define WEBVIEW2INSTALLERPATH "{{webview2_installer_path}}"
!define MINIMUMWEBVIEW2VERSION "{{minimum_webview2_version}}"
!define WINDOWSUNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall"
!define UNINSTKEY "${WINDOWSUNINSTKEY}\${PRODUCTNAME}"
!define MANUKEY "Software\${MANUFACTURER}"
!define MANUPRODUCTKEY "${MANUKEY}\${PRODUCTNAME}"
!define UNINSTALLERSIGNCOMMAND "{{uninstaller_sign_cmd}}"
!define ESTIMATEDSIZE "{{estimated_size}}"
!define STARTMENUFOLDER "{{start_menu_folder}}"

# additional plugins
;
; Keep above the includes below, they use plugin commands
!addplugindir "${ADDITIONALPLUGINSPATH}"

; Command line arguments without the executable path
Var InstallerArgs

; Raya's pages
Var RealPassive  ; /P and /UPDATE as given: both are set for a moment to reuse the reinstall
Var RealUpdate   ; logic, which then replaces an earlier installation in place, without asking
Var RayaScale    ; screen scale in percent (100 at 96 dpi)
Var RayaW        ; window client size, in pixels
Var RayaH
Var RayaPage     ; the page dialog being drawn
Var RayaLogoFile
Var RayaScaleTag ; 100, 125, 150 or 200: which button bitmap to use
Var RayaTitle    ; the install page's title and subtitle, changed if the install fails
Var RayaSub
Var RayaDone     ; 1 once the files are in: closing the window then is not a cancel

; Command line flags, set to 1 when the flag was passed to the installer
Var PassiveMode    ; /P
Var UpdateMode     ; /UPDATE
Var NoShortcutMode ; /NS

; Start menu folder picked in the start menu page,
; also used by the uninstaller to find the shortcut to delete
Var AppStartMenuFolder

; Uninstall registry key of a previous WiX installation,
; empty when we are not migrating away from WiX
Var WixUninstallKey

; Install directory of a previous installation, read from the registry
Var PreviousInstallDir

; Main binary name of a previous installation, read from the registry.
; We used to use the product name as main binary name,
; so this is not necessarily `${MAINBINARYNAME}.exe`
Var OldMainBinaryName

; Install directory passed with `/D=`, empty if there is none.
; Kept because `MULTIUSER_INIT` overwrites $INSTDIR when install mode is `both`
Var CmdLineInstallDir

; Version of a previous installation, empty if there is none
Var ExistingVersion

; How ${VERSION} compares to the version of a previous installation,
; 0 if equal, 1 if we are upgrading and -1 if we are downgrading
Var VersionCompareResult

; Macros and variables only, with no instructions and no dependency on installer
; state, so that they stay safe to include from anywhere in a template
!include "console.nsh"
!include "context.nsh"
!include "dpi.nsh"
!include "process.nsh"
!include "shell.nsh"

; Functions built on top of the macros above
!include "shortcuts.nsh"

Name "${PRODUCTNAME}"
BrandingText "${COPYRIGHT}"
OutFile "${OUTFILE}"

; We don't actually use this value as default install path,
; it's just for nsis to append the product name folder in the directory selector
; https://nsis.sourceforge.io/Reference/InstallDir
!define PLACEHOLDER_INSTALL_DIR "placeholder\${PRODUCTNAME}"
InstallDir "${PLACEHOLDER_INSTALL_DIR}"

VIProductVersion "${VERSIONWITHBUILD}"
VIAddVersionKey "ProductName" "${PRODUCTNAME}"
VIAddVersionKey "FileDescription" "${PRODUCTNAME}"
VIAddVersionKey "LegalCopyright" "${COPYRIGHT}"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"

; Uninstaller signing command
!if "${UNINSTALLERSIGNCOMMAND}" != ""
  !uninstfinalize '${UNINSTALLERSIGNCOMMAND}'
!endif

; Handle install mode, `perUser`, `perMachine` or `both`
!if "${INSTALLMODE}" == "perMachine"
  RequestExecutionLevel admin
!endif

!if "${INSTALLMODE}" == "currentUser"
  RequestExecutionLevel user
!endif

!if "${INSTALLMODE}" == "both"
  !define MULTIUSER_MUI
  !define MULTIUSER_INSTALLMODE_INSTDIR "${PRODUCTNAME}"
  !define MULTIUSER_INSTALLMODE_COMMANDLINE
  !if "${ARCH}" == "x64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !else if "${ARCH}" == "arm64"
    !define MULTIUSER_USE_PROGRAMFILES64
  !endif
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_KEY "${UNINSTKEY}"
  !define MULTIUSER_INSTALLMODE_DEFAULT_REGISTRY_VALUENAME "CurrentUser"
  !define MULTIUSER_INSTALLMODEPAGE_SHOWUSERNAME
  !define MULTIUSER_INSTALLMODE_FUNCTION SetMultiUserInstallLocation
  !define MULTIUSER_EXECUTIONLEVEL Highest
  !include MultiUser.nsh
!endif

; Installer icon, unless an installer hook already defined one
!if "${INSTALLERICON}" != ""
  !ifndef MUI_ICON
    !define MUI_ICON "${INSTALLERICON}"
  !endif
!endif

; Installer sidebar image
!if "${SIDEBARIMAGE}" != ""
  !define MUI_WELCOMEFINISHPAGE_BITMAP "${SIDEBARIMAGE}"
!endif

; Enable header images for installer and uninstaller pages when either image is configured.
!if "${HEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE
!else if "${UNINSTALLERHEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE
!endif

; Installer header image
!if "${HEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE_BITMAP "${HEADERIMAGE}"
!endif

; Uninstaller header image
!if "${UNINSTALLERHEADERIMAGE}" != ""
  !define MUI_HEADERIMAGE_UNBITMAP "${UNINSTALLERHEADERIMAGE}"
!endif

; Uninstaller icon, unless an installer hook already defined one
!if "${UNINSTALLERICON}" != ""
  !ifndef MUI_UNICON
    !define MUI_UNICON "${UNINSTALLERICON}"
  !endif
!endif

; Define registry key to store installer language
!define MUI_LANGDLL_REGISTRY_ROOT "HKCU"
!define MUI_LANGDLL_REGISTRY_KEY "${MANUPRODUCTKEY}"
!define MUI_LANGDLL_REGISTRY_VALUENAME "Installer Language"

; The classic window is restyled before it shows, and moves on by itself once files are in.
!define MUI_CUSTOMFUNCTION_GUIINIT RayaGuiInit
!define MUI_CUSTOMFUNCTION_ABORT RayaUserAbort
AutoCloseWindow true
Caption "$(rayaCaption)"

; Installer pages, must be ordered as they appear
; 1. An earlier installation: handled the way updates handle it, without asking
Page custom RayaReinstall

; 2. Start menu folder: never shown (no folder configured), needed by the install section
!define MUI_PAGE_CUSTOMFUNCTION_PRE Skip
!insertmacro MUI_PAGE_STARTMENU Application $AppStartMenuFolder

; 3. Installation, in Raya's colors
!define MUI_PAGE_CUSTOMFUNCTION_SHOW RayaInstShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE RayaInstLeave
!insertmacro MUI_PAGE_INSTFILES

; 4. Raya is ready
Page custom RayaFinishPage RayaFinishLeave /ENABLECANCEL

!include "pages\reinstall.nsh"

Function RunMainBinary
  nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" ""
FunctionEnd

; Uninstaller Pages
; 1. Confirm uninstall page
!include "pages\uninstall-confirm.nsh"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW un.ConfirmShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE un.ConfirmLeave
!define MUI_PAGE_CUSTOMFUNCTION_PRE un.SkipIfPassive
!insertmacro MUI_UNPAGE_CONFIRM

; 2. Uninstalling Page
!insertmacro MUI_UNPAGE_INSTFILES

;Languages
; PageReinstall reads the misspelled `choowHowToInstall` as a fallback, and makensis warns
; about a language string that is read but never set, so default it to an empty string for
; every language. This runs before the language files are included, so a custom language
; file that only defines the old spelling overrides the default and the fallback shows its
; text. `0` as the language id means the language inserted right above.
; TODO: remove the `choowHowToInstall` fallback in a future major version
{{#each languages}}
!insertmacro MUI_LANGUAGE "{{this}}"
LangString choowHowToInstall 0 ""
{{/each}}
!insertmacro MUI_RESERVEFILE_LANGDLL

LangString rayaCaption ${LANG_ENGLISH} "Install Raya"
LangString rayaInstalling ${LANG_ENGLISH} "Installing Raya"
LangString rayaUpdating ${LANG_ENGLISH} "Updating Raya"
LangString rayaInstallingSub ${LANG_ENGLISH} "This takes a few seconds."
LangString rayaCopying ${LANG_ENGLISH} "Copying files…"
LangString rayaReady ${LANG_ENGLISH} "Raya is ready"
LangString rayaReadySub ${LANG_ENGLISH} "Find it in the Start menu and on the desktop."
LangString rayaOpen ${LANG_ENGLISH} "Open Raya"
LangString rayaReadySubNoDesk ${LANG_ENGLISH} "Find it in the Start menu."
LangString rayaFailed ${LANG_ENGLISH} "Raya could not be installed"
!ifdef LANG_PORTUGUESEBR
LangString rayaCaption ${LANG_PORTUGUESEBR} "Instalar a Raya"
LangString rayaInstalling ${LANG_PORTUGUESEBR} "Instalando a Raya"
LangString rayaUpdating ${LANG_PORTUGUESEBR} "Atualizando a Raya"
LangString rayaInstallingSub ${LANG_PORTUGUESEBR} "Leva alguns segundos."
LangString rayaCopying ${LANG_PORTUGUESEBR} "Copiando arquivos…"
LangString rayaReady ${LANG_PORTUGUESEBR} "A Raya está pronta"
LangString rayaReadySub ${LANG_PORTUGUESEBR} "Ela também está no menu Iniciar e na área de trabalho."
LangString rayaOpen ${LANG_PORTUGUESEBR} "Abrir a Raya"
LangString rayaReadySubNoDesk ${LANG_PORTUGUESEBR} "Ela também está no menu Iniciar."
LangString rayaFailed ${LANG_PORTUGUESEBR} "Não foi possível instalar a Raya"
!endif

!define RAYA_BG 0x0E1013

; Logical pixels to screen pixels.
!macro RayaPx _out _v
  IntOp ${_out} ${_v} * $RayaScale
  IntOp ${_out} ${_out} / 100
!macroend

; A centered line of text across the page: y, height, font size (px), weight, color.
!macro RayaText _text _y _h _size _weight _color
  !insertmacro RayaPx $1 ${_y}
  !insertmacro RayaPx $2 ${_h}
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "${_text}", i 0x50000001, i 0, i r1, i $RayaW, i r2, p $RayaPage, p 0, p 0, p 0) p .r3'
  !insertmacro RayaPx $4 ${_size}
  IntOp $4 0 - $4
  System::Call 'gdi32::CreateFontW(i r4, i 0, i 0, i 0, i ${_weight}, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "Segoe UI") p .r5'
  SendMessage $3 ${WM_SETFONT} $5 1
  SetCtlColors $3 ${_color} ${RAYA_BG}
!macroend

; Rounded corners on a control: $0 = control, width, height, radius (screen px).
!macro RayaRound _hwnd _w _h _r
  StrCpy $R8 ${_r}
  IntOp $R6 ${_w} + 1
  IntOp $R7 ${_h} + 1
  System::Call 'gdi32::CreateRoundRectRgn(i 0, i 0, i R6, i R7, i R8, i R8) p .R9'
  System::Call 'user32::SetWindowRgn(p ${_hwnd}, p R9, i 1)'
!macroend

!macro RayaHide _id
  GetDlgItem $0 $HWNDPARENT ${_id}
  ShowWindow $0 ${SW_HIDE}
!macroend

Function RayaGuiInit
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .r0'
  ${If} $0 < 96
    StrCpy $0 96
  ${EndIf}
  IntOp $RayaScale $0 * 100
  IntOp $RayaScale $RayaScale / 96

  ; Dark title bar (Windows 10 20H1 and later), in the page's color on Windows 11
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i 1, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i 0x0013100E, i 4)'

  ; No classic chrome: buttons, branding line, header
  !insertmacro RayaHide 1
  !insertmacro RayaHide 2
  !insertmacro RayaHide 3
  !insertmacro RayaHide 1028
  !insertmacro RayaHide 1256
  !insertmacro RayaHide 1034
  !insertmacro RayaHide 1035
  !insertmacro RayaHide 1036
  !insertmacro RayaHide 1037
  !insertmacro RayaHide 1038
  !insertmacro RayaHide 1039
  !insertmacro RayaHide 1018
  SetCtlColors $HWNDPARENT "" ${RAYA_BG}

  ; A small window, kept where the classic one was centered
  System::Call '*(i, i, i, i) p .r1'
  System::Call 'user32::GetWindowRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i .r2, i .r3, i .r4, i .r5)'
  System::Call 'user32::GetClientRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i, i, i .r6, i .r7)'
  System::Free $1
  !insertmacro RayaPx $RayaW 460
  !insertmacro RayaPx $RayaH 300
  IntOp $8 $4 - $2
  IntOp $8 $8 - $6
  IntOp $8 $8 + $RayaW   ; new window width
  IntOp $9 $5 - $3
  IntOp $9 $9 - $7
  IntOp $9 $9 + $RayaH   ; new window height
  IntOp $R0 $4 - $2
  IntOp $R0 $R0 - $8
  IntOp $R0 $R0 / 2
  IntOp $R0 $R0 + $2
  IntOp $R1 $5 - $3
  IntOp $R1 $R1 - $9
  IntOp $R1 $R1 / 2
  IntOp $R1 $R1 + $3
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i R0, i R1, i r8, i r9, i 0x14)'

  ; The logo bitmap closest to this scale
  !insertmacro RayaPx $0 64
  ${If} $0 > 96
    StrCpy $RayaLogoFile "logo-128.bmp"
    StrCpy $RayaScaleTag 200
  ${ElseIf} $0 > 80
    StrCpy $RayaLogoFile "logo-96.bmp"
    StrCpy $RayaScaleTag 150
  ${ElseIf} $0 > 64
    StrCpy $RayaLogoFile "logo-80.bmp"
    StrCpy $RayaScaleTag 125
  ${Else}
    StrCpy $RayaLogoFile "logo-64.bmp"
    StrCpy $RayaScaleTag 100
  ${EndIf}
FunctionEnd

; The page dialog fills the window, in Raya's background.
Function RayaFitPage
  System::Call 'user32::SetWindowPos(p $RayaPage, p 0, i 0, i 0, i $RayaW, i $RayaH, i 0x14)'
  SetCtlColors $RayaPage "" ${RAYA_BG}
FunctionEnd

; The logo, centered, at y (logical px).
!macro RayaLogo _y
  !insertmacro RayaPx $5 64
  IntOp $6 $RayaW - $5
  IntOp $6 $6 / 2
  !insertmacro RayaPx $7 ${_y}
  System::Call 'user32::CreateWindowExW(i 0, w "STATIC", w "", i 0x5000000E, i r6, i r7, i r5, i r5, p $RayaPage, p 0, p 0, p 0) p .r8'
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\$RayaLogoFile", i 0, i r5, i r5, i 0x10) p .r9'
  SendMessage $8 0x172 0 $9
!macroend

Function RayaReinstall
  ; An earlier installation is replaced the way in-app updates replace it: in place, no
  ; questions. (An Abort inside PageReinstall skips this page; RayaInstShow restores both flags.)
  StrCpy $PassiveMode 1
  StrCpy $UpdateMode 1
  Call PageReinstall
  StrCpy $PassiveMode $RealPassive
  StrCpy $UpdateMode $RealUpdate
  Abort
FunctionEnd

Function RayaInstShow
  StrCpy $PassiveMode $RealPassive
  StrCpy $UpdateMode $RealUpdate
  FindWindow $RayaPage "#32770" "" $HWNDPARENT
  Call RayaFitPage
  GetDlgItem $0 $RayaPage 1016
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $RayaPage 1027
  ShowWindow $0 ${SW_HIDE}

  !insertmacro RayaHide 3
  !insertmacro RayaLogo 48
  ${If} $UpdateMode = 1
    !insertmacro RayaText "$(rayaUpdating)" 128 30 21 600 0xE8ECEF
    SendMessage $HWNDPARENT ${WM_SETTEXT} 0 "STR:$(rayaUpdating)"
  ${Else}
    !insertmacro RayaText "$(rayaInstalling)" 128 30 21 600 0xE8ECEF
  ${EndIf}
  StrCpy $RayaTitle $3
  !insertmacro RayaText "$(rayaInstallingSub)" 162 22 14 400 0x9AA3B2
  StrCpy $RayaSub $3

  ; Progress bar: flat, mint on a dark track, rounded
  GetDlgItem $0 $RayaPage 1004
  System::Call 'uxtheme::SetWindowTheme(p r0, w "", w "")'
  System::Call 'user32::SetWindowLongW(p r0, i -20, i 0)'
  System::Call 'user32::GetWindowLongW(p r0, i -16) i .r5'
  IntOp $5 $5 & 0xFF7FFFFF
  System::Call 'user32::SetWindowLongW(p r0, i -16, i r5)'
  SendMessage $0 0x409 0 0xA8D37D
  SendMessage $0 0x2001 0 0x251E1A
  !insertmacro RayaPx $1 40
  !insertmacro RayaPx $2 210
  !insertmacro RayaPx $4 6
  IntOp $3 $1 * 2
  IntOp $3 $RayaW - $3
  System::Call 'user32::SetWindowPos(p r0, p 0, i r1, i r2, i r3, i r4, i 0x34)'
  !insertmacro RayaRound $0 $3 $4 $4

  ; Status line under it
  GetDlgItem $0 $RayaPage 1006
  !insertmacro RayaPx $2 226
  !insertmacro RayaPx $4 20
  System::Call 'user32::SetWindowPos(p r0, p 0, i r1, i r2, i r3, i r4, i 0x14)'
  !insertmacro RayaPx $5 12
  IntOp $5 0 - $5
  System::Call 'gdi32::CreateFontW(i r5, i 0, i 0, i 0, i 400, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "Segoe UI") p .r6'
  SendMessage $0 ${WM_SETFONT} $6 1
  SetCtlColors $0 0x6B7380 ${RAYA_BG}
FunctionEnd

Function RayaFinishPage
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    Abort
  ${EndIf}
  StrCpy $RayaDone 1
  nsDialogs::Create 1018
  Pop $RayaPage
  Call RayaFitPage
  !insertmacro RayaHide 3

  !insertmacro RayaLogo 48
  !insertmacro RayaText "$(rayaReady)" 128 30 21 600 0xE8ECEF
  ${If} $NoShortcutMode = 1
    !insertmacro RayaText "$(rayaReadySubNoDesk)" 162 22 14 400 0x9AA3B2
  ${Else}
    !insertmacro RayaText "$(rayaReadySub)" 162 22 14 400 0x9AA3B2
  ${EndIf}

  ; The mint "Open Raya" button: a clickable picture (rounded, in the page's language)
  !insertmacro RayaPx $3 160
  !insertmacro RayaPx $4 40
  !insertmacro RayaPx $2 208
  IntOp $1 $RayaW - $3
  IntOp $1 $1 / 2
  ; The text is not drawn (a picture), but screen readers read it
  nsDialogs::CreateControl STATIC 0x5001010E 0 $1 $2 $3 $4 "$(rayaOpen)"
  Pop $0
  StrCpy $5 "en"
  !ifdef LANG_PORTUGUESEBR
    ${If} $LANGUAGE = ${LANG_PORTUGUESEBR}
      StrCpy $5 "pt"
    ${EndIf}
  !endif
  System::Call 'user32::LoadImageW(p 0, w "$PLUGINSDIR\button-$5-$RayaScaleTag.bmp", i 0, i r3, i r4, i 0x10) p .r6'
  SendMessage $0 0x172 0 $6
  ${NSD_OnClick} $0 RayaOpen
  nsDialogs::Show
FunctionEnd

; Clicking the button is the same as pressing Enter: the page is left and Raya opens.
Function RayaOpen
  Pop $0
  SendMessage $HWNDPARENT ${WM_COMMAND} 1 0
FunctionEnd

Function RayaFinishLeave
  Call RunMainBinary
FunctionEnd

; Leaving the install page: after a failure, say so and offer a way to close.
Function RayaInstLeave
  IfAbort 0 done
    SendMessage $RayaTitle ${WM_SETTEXT} 0 "STR:$(rayaFailed)"
    ShowWindow $RayaSub ${SW_HIDE}
    GetDlgItem $0 $RayaPage 1006
    SetCtlColors $0 0xE8ECEF ${RAYA_BG}
    ; The Close button, inside the small window
    GetDlgItem $0 $HWNDPARENT 2
    SendMessage $0 ${WM_SETTEXT} 0 "STR:$(^CloseBtn)"
    !insertmacro RayaPx $1 96
    !insertmacro RayaPx $2 30
    !insertmacro RayaPx $3 16
    IntOp $4 $RayaW - $1
    IntOp $4 $4 - $3
    IntOp $5 $RayaH - $2
    IntOp $5 $5 - $3
    ; The page covers the whole window: let it leave the button visible on top of it
    System::Call 'user32::GetWindowLongW(p $RayaPage, i -16) i .r6'
    IntOp $6 $6 | 0x04000000
    System::Call 'user32::SetWindowLongW(p $RayaPage, i -16, i r6)'
    System::Call 'user32::SetWindowPos(p r0, p 0, i r4, i r5, i r1, i r2, i 0x40)'
    EnableWindow $0 1
    System::Call 'user32::InvalidateRect(p $RayaPage, p 0, i 1)' 
  done:
FunctionEnd

; Closing the window on the last page is a normal way out, not a failed install.
Function RayaUserAbort
  ${If} $RayaDone = 1
    SetErrorLevel 0
  ${EndIf}
FunctionEnd
{{#each language_files}}
  !include "{{this}}"
{{/each}}

Function .onInit
  ${GetParameters} $InstallerArgs
  ${GetOptions} $InstallerArgs "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}

  ${GetOptions} $InstallerArgs "/NS" $NoShortcutMode
  ${IfNot} ${Errors}
    StrCpy $NoShortcutMode 1
  ${EndIf}

  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  StrCpy $RealPassive $PassiveMode
  StrCpy $RealUpdate $UpdateMode
  ${IfNot} ${Silent}
    InitPluginsDir
    File "/oname=$PLUGINSDIR\logo-64.bmp" "${TAURIDIR}\installer\logo-64.bmp"
    File "/oname=$PLUGINSDIR\logo-80.bmp" "${TAURIDIR}\installer\logo-80.bmp"
    File "/oname=$PLUGINSDIR\logo-96.bmp" "${TAURIDIR}\installer\logo-96.bmp"
    File "/oname=$PLUGINSDIR\logo-128.bmp" "${TAURIDIR}\installer\logo-128.bmp"
    File "/oname=$PLUGINSDIR\button-pt-100.bmp" "${TAURIDIR}\installer\button-pt-100.bmp"
    File "/oname=$PLUGINSDIR\button-pt-125.bmp" "${TAURIDIR}\installer\button-pt-125.bmp"
    File "/oname=$PLUGINSDIR\button-pt-150.bmp" "${TAURIDIR}\installer\button-pt-150.bmp"
    File "/oname=$PLUGINSDIR\button-pt-200.bmp" "${TAURIDIR}\installer\button-pt-200.bmp"
    File "/oname=$PLUGINSDIR\button-en-100.bmp" "${TAURIDIR}\installer\button-en-100.bmp"
    File "/oname=$PLUGINSDIR\button-en-125.bmp" "${TAURIDIR}\installer\button-en-125.bmp"
    File "/oname=$PLUGINSDIR\button-en-150.bmp" "${TAURIDIR}\installer\button-en-150.bmp"
    File "/oname=$PLUGINSDIR\button-en-200.bmp" "${TAURIDIR}\installer\button-en-200.bmp"
  ${EndIf}

  !if "${DISPLAYLANGUAGESELECTOR}" == "true"
    !insertmacro MUI_LANGDLL_DISPLAY
  !endif

  !insertmacro SetContext

  ${If} $INSTDIR != "${PLACEHOLDER_INSTALL_DIR}"
    ; Remember the install dir passed with `/D=`,
    ; `MULTIUSER_INIT` overwrites $INSTDIR when install mode is `both`
    StrCpy $CmdLineInstallDir $INSTDIR
  ${Else}
    ; Set default install location
    !if "${INSTALLMODE}" == "perMachine"
      ${If} ${RunningX64}
        !if "${ARCH}" == "x64"
          StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
        !else if "${ARCH}" == "arm64"
          StrCpy $INSTDIR "$PROGRAMFILES64\${PRODUCTNAME}"
        !else
          StrCpy $INSTDIR "$PROGRAMFILES32\${PRODUCTNAME}"
        !endif
      ${Else}
        StrCpy $INSTDIR "$PROGRAMFILES\${PRODUCTNAME}"
      ${EndIf}
    !else if "${INSTALLMODE}" == "currentUser"
      StrCpy $INSTDIR "$LOCALAPPDATA\${PRODUCTNAME}"
    !endif

    Call RestorePreviousInstallLocation
  ${EndIf}


  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_INIT
  !endif

  ; Abort downgrades if they are disabled, in the modes that skip the reinstall page choice:
  ; silent, passive and update
  !if "${ALLOWDOWNGRADES}" == "false"
  ${If} ${Silent}
  ${OrIf} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    ; Compare with the same installation the reinstall page would: a WiX one first
    Call FindWixInstall
    ${If} $WixSearchResult != ""
      ReadRegStr $ExistingVersion HKLM "$WixSearchResult" "DisplayVersion"
    ${Else}
      ReadRegStr $ExistingVersion SHCTX "${UNINSTKEY}" "DisplayVersion"
    ${EndIf}
    nsis_tauri_utils::SemverCompare "${VERSION}" $ExistingVersion
    Pop $VersionCompareResult
    ; If downgrading
    ${If} $VersionCompareResult = -1
      ${If} ${Silent}
        !insertmacro WriteErrorToConsole "$(silentDowngrades)"
      ${Else}
        MessageBox MB_ICONSTOP "$(silentDowngrades)"
      ${EndIf}
      Abort
    ${EndIf}
  ${EndIf}
  !endif
FunctionEnd

; Sections run in the order they are declared,
; so this has to stay above `Section Install`
!include "webview2.nsh"

; Size of the installation in KB and the amount of files and directories
; it contains, only the size is used but `${GetSize}` needs all three
Var InstalledSize
Var InstalledFileCount
Var InstalledDirCount

Section Install
  ; Only Raya's own lines and abort messages reach the status line (not every file name)
  SetDetailsPrint none
  SetOutPath $INSTDIR
  SetDetailsPrint textonly
  DetailPrint "$(rayaCopying)"

  !ifmacrodef NSIS_HOOK_PREINSTALL
    !insertmacro NSIS_HOOK_PREINSTALL
  !endif

  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  SetDetailsPrint none

  ; Copy main executable
  File "${MAINBINARYSRCPATH}"

  ; Copy resources
  {{#each resources_dirs}}
    CreateDirectory "$INSTDIR\\{{this}}"
  {{/each}}
  {{#each resources}}
    File /a "/oname={{this.[1]}}" "{{no-escape @key}}"
  {{/each}}

  ; Copy external binaries
  {{#each binaries}}
    File /a "/oname={{this}}" "{{no-escape @key}}"
  {{/each}}

  ; Create file associations
  {{#each file_associations as |association| ~}}
    {{#each association.ext as |ext| ~}}
      {{#with (association-description association.description ext) as |description| ~}}
         !insertmacro APP_ASSOCIATE "{{ext}}" "{{or association.name ext}}" "{{description}}" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0" "Open with ${PRODUCTNAME}" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
      {{/with}}
    {{/each}}
  {{/each}}

  ; Register deep links
  {{#each deep_link_protocols as |protocol| ~}}
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}" "URL Protocol" ""
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}" "" "URL:${BUNDLEID} protocol"
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
    WriteRegStr SHCTX "Software\Classes\\{{protocol}}\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  {{/each}}

  ; Create uninstaller
  WriteUninstaller "$INSTDIR\uninstall.exe"

  ; Save $INSTDIR in registry for future installations
  WriteRegStr SHCTX "${MANUPRODUCTKEY}" "" $INSTDIR

  !if "${INSTALLMODE}" == "both"
    ; Save install mode to be selected by default for the next installation such as updating
    ; or when uninstalling
    WriteRegStr SHCTX "${UNINSTKEY}" $MultiUser.InstallMode 1
  !endif

  ; Remove old main binary if it doesn't match new main binary name
  ReadRegStr $OldMainBinaryName SHCTX "${UNINSTKEY}" "MainBinaryName"
  ${If} $OldMainBinaryName != ""
  ${AndIf} $OldMainBinaryName != "${MAINBINARYNAME}.exe"
    Delete "$INSTDIR\$OldMainBinaryName"
  ${EndIf}

  ; Save current MAINBINARYNAME for future updates
  WriteRegStr SHCTX "${UNINSTKEY}" "MainBinaryName" "${MAINBINARYNAME}.exe"

  ; Registry information for add/remove programs
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayIcon" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
  WriteRegStr SHCTX "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr SHCTX "${UNINSTKEY}" "Publisher" "${MANUFACTURER}"
  WriteRegStr SHCTX "${UNINSTKEY}" "InstallLocation" "$\"$INSTDIR$\""
  WriteRegStr SHCTX "${UNINSTKEY}" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  ; For winget and other tools that uninstall without anyone there: no language or confirm window
  WriteRegStr SHCTX "${UNINSTKEY}" "QuietUninstallString" "$\"$INSTDIR\uninstall.exe$\" /S"
  WriteRegDWORD SHCTX "${UNINSTKEY}" "NoModify" "1"
  WriteRegDWORD SHCTX "${UNINSTKEY}" "NoRepair" "1"

  ${GetSize} "$INSTDIR" "/M=uninstall.exe /S=0K /G=0" $InstalledSize $InstalledFileCount $InstalledDirCount
  ; GetSize writes its own counts in the status line: show ours again
  SetDetailsPrint textonly
  DetailPrint "$(rayaCopying)"
  SetDetailsPrint none
  IntOp $InstalledSize $InstalledSize + ${ESTIMATEDSIZE}
  IntFmt $InstalledSize "0x%08X" $InstalledSize
  WriteRegDWORD SHCTX "${UNINSTKEY}" "EstimatedSize" "$InstalledSize"

  !if "${HOMEPAGE}" != ""
    WriteRegStr SHCTX "${UNINSTKEY}" "URLInfoAbout" "${HOMEPAGE}"
    WriteRegStr SHCTX "${UNINSTKEY}" "URLUpdateInfo" "${HOMEPAGE}"
    WriteRegStr SHCTX "${UNINSTKEY}" "HelpLink" "${HOMEPAGE}"
  !endif

  ; Create start menu shortcut
  !insertmacro MUI_STARTMENU_WRITE_BEGIN Application
    Call CreateOrUpdateStartMenuShortcut
  !insertmacro MUI_STARTMENU_WRITE_END

  ; Desktop shortcut (Raya's installer has no finish page to offer it)
  Call CreateOrUpdateDesktopShortcut

  !ifmacrodef NSIS_HOOK_POSTINSTALL
    !insertmacro NSIS_HOOK_POSTINSTALL
  !endif

  ; Auto close this page for passive mode
  ${If} $PassiveMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

; Arguments passed with the `/ARGS` flag,
; forwarded to the app when it is started by the installer
Var LaunchArgs

Function .onInstSuccess
  ; Check for `/R` flag only in silent and passive installers because
  ; GUI installer has a toggle for the user to (re)start the app
  ${If} $PassiveMode = 1
  ${OrIf} ${Silent}
    ${GetParameters} $InstallerArgs
    ${GetOptions} $InstallerArgs "/R" $LaunchArgs
    ${IfNot} ${Errors}
      ${GetOptions} $InstallerArgs "/ARGS" $LaunchArgs
      nsis_tauri_utils::RunAsUser "$INSTDIR\${MAINBINARYNAME}.exe" "$LaunchArgs"
    ${EndIf}
  ${EndIf}
FunctionEnd

Function un.onInit
  !insertmacro SetContext

  !if "${INSTALLMODE}" == "both"
    !insertmacro MULTIUSER_UNINIT
  !endif

  !insertmacro MUI_UNGETLANGUAGE

  ${un.GetParameters} $InstallerArgs
  ${GetOptions} $InstallerArgs "/P" $PassiveMode
  ${IfNot} ${Errors}
    StrCpy $PassiveMode 1
  ${EndIf}

  ${GetOptions} $InstallerArgs "/UPDATE" $UpdateMode
  ${IfNot} ${Errors}
    StrCpy $UpdateMode 1
  ${EndIf}

  ; Delete app data without user interaction (e.g. in silent or passive mode),
  ; also pre-checks the `Delete app data` check box in interactive mode
  ${GetOptions} $InstallerArgs "/DELETEAPPDATA" $DeleteAppDataCheckboxState
  ${IfNot} ${Errors}
    StrCpy $DeleteAppDataCheckboxState 1
  ${EndIf}
FunctionEnd

{{#if deep_link_protocols}}
; Command a deep link protocol is registered to open,
; used to check whether the protocol belongs to this app
Var DeepLinkCommand
{{/if}}

Section Uninstall

  !ifmacrodef NSIS_HOOK_PREUNINSTALL
    !insertmacro NSIS_HOOK_PREUNINSTALL
  !endif

  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"

  ; Delete the app directory and its content from disk
  ; Copy main executable
  Delete "$INSTDIR\${MAINBINARYNAME}.exe"

  ; Delete resources
  {{#each resources}}
    Delete "$INSTDIR\\{{this.[1]}}"
  {{/each}}

  ; Delete external binaries
  {{#each binaries}}
    Delete "$INSTDIR\\{{this}}"
  {{/each}}

  ; Delete app associations
  {{#each file_associations as |association| ~}}
    {{#each association.ext as |ext| ~}}
      !insertmacro APP_UNASSOCIATE "{{ext}}" "{{or association.name ext}}"
    {{/each}}
  {{/each}}

  ; Delete deep links
  {{#each deep_link_protocols as |protocol| ~}}
    ReadRegStr $DeepLinkCommand SHCTX "Software\Classes\\{{protocol}}\shell\open\command" ""
    ${If} $DeepLinkCommand == "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
      DeleteRegKey SHCTX "Software\Classes\\{{protocol}}"
    ${EndIf}
  {{/each}}


  ; Delete uninstaller
  Delete "$INSTDIR\uninstall.exe"

  {{#each resources_ancestors}}
  RMDir /REBOOTOK "$INSTDIR\\{{this}}"
  {{/each}}
  RMDir "$INSTDIR"

  ; Remove shortcuts if not updating
  ${If} $UpdateMode <> 1
    !insertmacro DeleteAppUserModelId

    ; Remove start menu shortcut
    !insertmacro MUI_STARTMENU_GETFOLDER Application $AppStartMenuFolder
    !insertmacro IsShortcutTarget "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $ShortcutTargetMatches
    ${If} $ShortcutTargetMatches = 1
      !insertmacro UnpinShortcut "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
      Delete "$SMPROGRAMS\$AppStartMenuFolder\${PRODUCTNAME}.lnk"
      RMDir "$SMPROGRAMS\$AppStartMenuFolder"
    ${EndIf}
    !insertmacro IsShortcutTarget "$SMPROGRAMS\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $ShortcutTargetMatches
    ${If} $ShortcutTargetMatches = 1
      !insertmacro UnpinShortcut "$SMPROGRAMS\${PRODUCTNAME}.lnk"
      Delete "$SMPROGRAMS\${PRODUCTNAME}.lnk"
    ${EndIf}

    ; Remove desktop shortcuts
    !insertmacro IsShortcutTarget "$DESKTOP\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    Pop $ShortcutTargetMatches
    ${If} $ShortcutTargetMatches = 1
      !insertmacro UnpinShortcut "$DESKTOP\${PRODUCTNAME}.lnk"
      Delete "$DESKTOP\${PRODUCTNAME}.lnk"
    ${EndIf}
  ${EndIf}

  ; Remove registry information for add/remove programs
  !if "${INSTALLMODE}" == "both"
    DeleteRegKey SHCTX "${UNINSTKEY}"
  !else if "${INSTALLMODE}" == "perMachine"
    DeleteRegKey HKLM "${UNINSTKEY}"
  !else
    DeleteRegKey HKCU "${UNINSTKEY}"
  !endif

  ; Removes the Autostart entry for ${PRODUCTNAME} from the HKCU Run key if it exists.
  ; This ensures the program does not launch automatically after uninstallation if it exists.
  ; If it doesn't exist, it does nothing.
  ; We do this when not updating (to preserve the registry value on updates)
  ${If} $UpdateMode <> 1
    DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "${PRODUCTNAME}"
  ${EndIf}

  ; Delete app data if the checkbox is selected
  ; and if not updating
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ; Clear the install location $INSTDIR from registry
    DeleteRegKey SHCTX "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty SHCTX "${MANUKEY}"

    ; Clear the install language from registry
    DeleteRegValue HKCU "${MANUPRODUCTKEY}" "Installer Language"
    DeleteRegKey /ifempty HKCU "${MANUPRODUCTKEY}"
    DeleteRegKey /ifempty HKCU "${MANUKEY}"

    SetShellVarContext current
    RmDir /r "$APPDATA\${BUNDLEID}"
    RmDir /r "$LOCALAPPDATA\${BUNDLEID}"
  ${EndIf}

  !ifmacrodef NSIS_HOOK_POSTUNINSTALL
    !insertmacro NSIS_HOOK_POSTUNINSTALL
  !endif

  ; Auto close if passive mode or updating
  ${If} $PassiveMode = 1
  ${OrIf} $UpdateMode = 1
    SetAutoClose true
  ${EndIf}
SectionEnd

!if "${INSTALLMODE}" == "both"
Function SetMultiUserInstallLocation
  ; MultiUser defaults to the installer's Program Files folder. Use the app's
  ; architecture when a native x64 installer contains a 32-bit application.
  !if "${ARCH}" == "x86"
    ${If} $MultiUser.InstallMode == "AllUsers"
      StrCpy $INSTDIR "$PROGRAMFILES32\${PRODUCTNAME}"
    ${EndIf}
  !endif

  Call RestorePreviousInstallLocation
FunctionEnd
!endif

Function RestorePreviousInstallLocation
  ; Install dir passed with `/D=` takes precedence
  ${If} $CmdLineInstallDir != ""
    StrCpy $INSTDIR $CmdLineInstallDir
    Return
  ${EndIf}

  Call GetPreviousInstallLocation
  StrCmp $PreviousInstallDir "" +2 0
    StrCpy $INSTDIR $PreviousInstallDir
FunctionEnd

Function GetPreviousInstallLocation
  ; The registered uninstaller path does not depend on the publisher, which may
  ; have changed since the previous installation. Strip its surrounding quotes.
  ReadRegStr $PreviousInstallDir SHCTX "${UNINSTKEY}" "UninstallString"
  StrCpy $PreviousInstallDir $PreviousInstallDir -1 1
  ${GetParent} $PreviousInstallDir $PreviousInstallDir
FunctionEnd

Function Skip
  Abort
FunctionEnd

Function un.SkipIfPassive
  ${IfThen} $PassiveMode = 1  ${|} Abort ${|}
FunctionEnd
