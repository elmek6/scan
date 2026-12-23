@echo off
rem Konsolun QuickEdit kipi kapali yeni pencerede yeniden basla: QuickEdit acikken pencereye
rem tiklamak onu "Select" kipine alir ve cikti yazan her sureci (cargo) bir tusa basilana kadar
rem dondurur. Ayar pencere acilirken okunur, calisan pencerede degistirilemez; o yuzden bu
rem pencerenin basligina ozel anahtar (HKCU\Console\<baslik>) yazilir, genel ayara dokunulmaz.
if not "%~1"=="--qe" (
    reg add "HKCU\Console\Scan+ Derle" /v QuickEdit /t REG_DWORD /d 0 /f >nul 2>&1
    start "Scan+ Derle" cmd /c ""%~f0" --qe"
    exit /b 0
)
rem Bicim denetimi + clippy + testler; gecerse release derlemesi, dagitim klasoru,
rem kisayollar ve program acilir. Hicbir yerde tus beklenmez.
chcp 65001 >nul
cd /d "%~dp0"

if not exist "%USERPROFILE%\.cargo\bin\cargo.exe" (
    echo cargo bulunamadi: "%USERPROFILE%\.cargo\bin\cargo.exe"
    echo Rust kurulu degil ya da baska bir yerde. rustup ile kurun.
    goto :dur
)
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
rem Cargo ikilisi scanplus.exe (crate adinda + olamaz); kullanicinin actigi dosya Scan+.exe.
set "BUILT=%~dp0target\release\scanplus.exe"
set "DIST=%~dp0portable"
set "EXE=%DIST%\Scan+.exe"

rem Acik Scan+'i duzgunce kapat (kaydedilmemis tarama varsa program sorar), 60 sn bekle.
call :running
if errorlevel 1 goto :derle
echo Scan+ kapatiliyor ^(kaydedilmemis tarama varsa programdaki soruyu yanitlayin^)...
taskkill /IM Scan+.exe >nul 2>&1
for /L %%i in (1,1,60) do (
    call :running
    if errorlevel 1 goto :derle
    ping -n 2 127.0.0.1 >nul
)
echo Scan+ kapanmadi. Programi kapatip Derle'yi yeniden calistirin.
goto :dur

:derle
echo === Bicim denetimi ===
cargo fmt --check
if errorlevel 1 (
    echo.
    echo Bicim bozuk. "cargo fmt" ile duzeltin.
    goto :dur
)

echo === Clippy ===
cargo clippy --all-targets -- -D warnings
if errorlevel 1 (
    echo.
    echo Clippy uyari verdi, derleme yapilmadi.
    goto :dur
)

echo === Cokmeme denetimi ^(uretim kodunda unwrap/expect/panic yok^) ===
cargo clippy --workspace --lib --bins -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic -D clippy::unreachable
if errorlevel 1 (
    echo.
    echo Uretim kodunda unwrap/expect/panic var, derleme yapilmadi.
    goto :dur
)

echo === Testler ===
cargo test
if errorlevel 1 (
    echo.
    echo Testler basarisiz oldu, derleme yapilmadi.
    goto :dur
)

echo.
echo === Release derlemesi ===
cargo build --release
if errorlevel 1 (
    echo.
    echo Derleme basarisiz.
    goto :dur
)
if not exist "%BUILT%" (
    echo.
    echo Derleme bitti ama program yok: "%BUILT%"
    goto :dur
)

rem Dagitim klasoru: portable = Scan+.exe + VCRUNTIME140.dll + ucuncu taraf lisanslari (tasinabilir, kurulum yok).
rem Klasor silinmez, yalnizca bu dosyalarin uzerine yazilir.
mkdir "%DIST%\LICENSES" >nul 2>&1
copy /Y "%BUILT%" "%EXE%" >nul
if errorlevel 1 (
    echo.
    echo Program klasore kopyalanamadi: "%EXE%"
    goto :dur
)
rem Exe'nin istedigi Visual C++ calisma kitapligi yaninda durur: baska bilgisayarda kurulum gerekmez.
copy /Y "%SystemRoot%\System32\vcruntime140.dll" "%DIST%\VCRUNTIME140.dll" >nul
if errorlevel 1 (
    echo.
    echo VCRUNTIME140.dll klasore kopyalanamadi.
    goto :dur
)
if exist "%~dp0assets\icons\LICENSE.txt" copy /Y "%~dp0assets\icons\LICENSE.txt" "%DIST%\LICENSES\icons-LICENSE.txt" >nul
powershell -NoProfile -Command "$m = Get-ChildItem -LiteralPath '%DIST%' -Recurse -File | Measure-Object Length -Sum; '{0} dosya, {1:N1} MB' -f $m.Count, ($m.Sum / 1MB)" > "%~dp0target\boyut.txt"
set /p BOYUT=<"%~dp0target\boyut.txt"
echo Dagitim klasoru: %DIST% ^(%BOYUT%^)

rem Masaustu ve kokteki Scan+ kisayolu yeni exe'yi acsin, kokte Derle kisayolu olsun.
powershell -NoProfile -Command "$s = New-Object -ComObject WScript.Shell; $exe = '%EXE%'; $desk = [Environment]::GetFolderPath('Desktop'); foreach ($p in @((Join-Path $desk 'Scan+.lnk'), '%~dp0Scan+.lnk')) { $l = $s.CreateShortcut($p); $l.TargetPath = $exe; $l.WorkingDirectory = Split-Path $exe; $l.IconLocation = $exe + ',0'; $l.Save() }; $l = $s.CreateShortcut('%~dp0Derle.lnk'); $l.TargetPath = '%~dp0Derle.bat'; $l.WorkingDirectory = '%~dp0'; $l.Save()"

echo.
echo Hazir: %EXE%  ^(yeni surum aciliyor^)
rem "start" ile acilan program bu konsolun cikti kanalini devralir: Derle'yi bir ajan calistirip
rem ciktiyi okuyorsa komutu program kapanana kadar bitmez. Start-Process (ShellExecute) devralmaz.
powershell -NoProfile -Command "Start-Process -FilePath '%EXE%' -WorkingDirectory '%DIST%'"
ping -n 6 127.0.0.1 >nul
exit /b 0

:running
tasklist /FI "IMAGENAME eq Scan+.exe" | "%SystemRoot%\System32\find.exe" /I "Scan+.exe" >nul
if errorlevel 1 exit /b 1
exit /b 0

rem Hata: tus beklenmez; mesaj okunabilsin diye pencere 30 sn acik kalir, sonra kendiliginden kapanir.
:dur
echo.
echo Pencere 30 sn sonra kendiliginden kapanacak.
ping -n 31 127.0.0.1 >nul
exit /b 1
