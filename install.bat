@echo off
rem Compila o mod e instala em <jogo>\mods\tfm2_classic_ui\. Feche o jogo antes.
rem Uso: install.bat ["C:\caminho\do\Teamfight Manager2"]
setlocal
set GAME=%~1
if "%GAME%"=="" set GAME=C:\Program Files (x86)\Steam\steamapps\common\Teamfight Manager2
if not exist "%GAME%\TeamfightManager2.exe" (
  echo Nao achei o jogo em "%GAME%". Passe a pasta do jogo como argumento.
  exit /b 1
)
cd /d "%~dp0"

if not exist "mod\mod-api-stable" (
  xcopy /e /i /q /y "%GAME%\mod-sdk-stable\mod-api-stable" "mod\mod-api-stable" >nul || exit /b 1
)

pushd mod\tfm2_classic_ui
cargo build --release || (popd & exit /b 1)
popd

set DEST=%GAME%\mods\tfm2_classic_ui
if not exist "%DEST%" mkdir "%DEST%"
copy /y "mod\tfm2_classic_ui\target\release\tfm2_classic_ui.dll" "%DEST%\" >nul || exit /b 1
copy /y "mod\tfm2_classic_ui\mod.mod_info" "%DEST%\" >nul || exit /b 1
xcopy /i /q /y "mod\tfm2_classic_ui\text" "%DEST%\text" >nul || exit /b 1
copy /y "mod\tfm2_classic_ui\preview.png" "%DEST%\" >nul || exit /b 1
rem mod.workshop_id: sem ele o uploader cria um item NOVO na Workshop.
if exist "mod\tfm2_classic_ui\mod.workshop_id" copy /y "mod\tfm2_classic_ui\mod.workshop_id" "%DEST%\" >nul
echo Instalado em "%DEST%".
