# Scan+ — ScanIt'in saf Rust'a taşınma planı (2026-10-25)

Kurallar `AGENTS.md`'de, durum ve süreler kökteki `ASAMALAR.md`'de; bu dosya mimariyi ve
aşamaların içeriğini tutar.

Kaynak: `C:\DEPO-1\FIXED\pl\Phyton\ScanIt` (Python 3.14 + PySide6 + Pillow + numpy + pywin32;
~4.900 satır program, ~1.800 satır test). Kardeş Rust projesi: `..\PDF Touch+` (aynı usul).
Hedef: **aynı özellikler, aynı görünüm**, tek exe, Python'suz, Qt'siz.

> **2026-12-23:** arayüz Slint'ten **iced 0.14**'e taşındı (kullanıcı kararı). Aşağıda Slint geçen
> yerler ilk plandır; geçerli olan `AGENTS.md`'dir.

## 1. PDF Touch+'tan çıkan dersler

1. **Arayüz için doğrudan Slint.** PDF Touch+ önce egui ile bitti, sonra "yerel hissettirmiyor"
   denip Slint'e taşınıyor; egui'ye harcanan iş çöpe gidiyor. Scan+ baştan Slint 1.18 (software
   renderer, winit) ile yazılır. egui hiç girmez.
2. **Mantık çizimden ayrı.** `controller`, `gesture`, `action`, `dialogform` gibi Slint bilmeyen
   modüller pencere açmadan test edilir; Python'daki `test_ui.py` (1.200 satır) böyle karşılanır.
3. **Çekirdek ucuz ve doğrulanabilir, pahalı kalem arayüz.** Çekirdek Python ile karşılaştırma
   betikleriyle (`tools/karsilastir_*.py`) birebir doğrulanır; arayüz ise gözle denenir.
4. **Yeniden kullanılacak hazır parçalar** (PDF Touch+'tan kopyalanıp uyarlanır, kaynak notuyla):
   `pdftouch-print` (ScanIt'in `printing.py`'si zaten PDFTouch'tan geldi), `winprint.rs` +
   `printjob.rs` (GDI yazdırma), `printform.rs` + Print penceresi, `store.rs` (ayar dosyası +
   QSettings'ten devralma), `action.rs` / `keymap.rs` / `slintmenu.rs` (her şey bir komut),
   `dialogform.rs` (diyaloglar veri olarak), `sysclip.rs` (pano), `icons.rs`, `appicon.rs`,
   `ui/main.slint`'teki `Colors`, `ToolItem` ve `FormDialog` bileşenleri, `Derle.bat`, `layers.rs`.
   Kural: ortak crate **yok** (iki depo birbirine bağlanmaz). İleride istenirse ayrı karar.

## 2. Mimari: katmanlar (crate'ler)

`tests/layers.rs` zorlar: bir crate yalnızca kendinden alttakine bağlanır.

| Katman | Crate | İçerik (Python karşılığı) | Dış bağımlılık |
|---|---|---|---|
| L0 | `scanplus-core` | `model` (Rect mm, ScanRequest, ColorMode, Source), `rulers`, `session` (stamp_name, estimated_size, crop hesabı), `process` (döndürme enum'ları, açı hesabı, tone_curve, clip/stretch), `output` dosya adı kuralları (`next_path`, `free_path`, `file_paths`) | **yok** |
| L0 | `scanplus-canon` | Canon iClass protokolünün saf kısmı (`make_command`, checksum, `check_answer`, `scan_param_block`, `planar_to_rgb`, oturum durum makinesi bir `Port` trait'i üstünde) | yok |
| L0 | `scanplus-print` | yazdırma yerleşim aritmetiği (`pdftouch-print`'ten) | yok |
| L0 | `scanplus-settings` | tipli ayar anahtarları (`ui/settings.py`), Python'daki saklanan adlarla aynı | yok |
| L1 | `scanplus-raster` | Gri/RGB/1-bit resim tipi ve Pillow algoritmalarının birebir kopyası: convert, invert, LUT, GaussianBlur, UnsharpMask, eşik, transpose, BICUBIC affine (`angled`), LANCZOS resize, `to_height`, `auto_crop`, demo sayfası (`fake.render_sheet`) | **yok** (yalnızca `scanplus-core`: `Adjustments`, `ColorMode`) |
| L2 | `scanplus-io` | JPEG/PNG/TIFF/PDF yazma (dpi bilgisiyle, çok sayfalı), Open... için resim okuma | `image`, `png`, `tiff`, `fax`, `pdf-writer`, `miniz_oxide` |
| L2 | `scanplus-device` | `Scanner`/`Backend` trait'leri, Demo arka ucu, USB portu (SetupAPI + CreateFile + overlapped I/O), WIA 2.0 (COM) | `windows-sys`, `windows` |
| L4 | `scanplus-app` | arayüz: yalnızca burası iced bilir | `iced`, `png`, `rfd`, `clipboard-win`, `windows-sys`, `winresource` |

Notlar:
- Görüntü işleme **elle** yazılır (`imageproc` vb. yok): Python ile aynı sonucu vermenin tek
  yolu Pillow'un algoritmasını izlemek. Karşılaştırma piksel piksel; kabul: birebir ya da
  ±1 (yuvarlama), sapma `DURUM.md > Bilinen sapmalar`'a yazılır.
- JPEG baytları Pillow'unkiyle aynı olamaz (farklı kodlayıcı): JPEG çözülüp piksel farkı ölçülür.
- Tarama iş parçacığı: `std::thread` + `mpsc` + `AtomicBool` (iptal); arayüze
  `later::post` ile döner. Resimler `Arc` içinde, yerinde değiştirilmez
  (Python'daki "yenisi atanır" kuralı) → Undo/Redo anlık görüntüsü ucuz.
- Exe adı `Scan+.exe` (kullanıcı kararı). Cargo ikilisi `scanplus` (crate adında `+` olamaz),
  `Derle.bat` onu `target\dist\Scan+\Scan+.exe` olarak kopyalar. Python'un `ScanIt.exe`'siyle
  karışmaz: iki `Derle.bat` birbirinin programını `taskkill` ile kapatmaz.

## 3. Kütüphaneler

| Ne için | Crate | Not |
|---|---|---|
| Arayüz | `iced` 0.14 | `wgpu` + yedek olarak yazılım çizici (`tiny-skia`), `canvas`, `advanced` |
| Dosya pencereleri | `rfd` 0.16 | Windows'un kendi Open/Save penceresi |
| Pano | `clipboard-win` 5 | Copy: resim DIB olarak |
| Windows API | `windows-sys` 0.61 | SetupAPI, CreateFile/DeviceIoControl/ReadFile/WriteFile (overlapped), GDI yazdırma, GetLocalTime |
| WIA (yedek tarayıcı yolu) | `windows` (COM) | `Win32_Devices_ImageAcquisition`: IWiaDevMgr2 / IWiaItem2 / IWiaTransfer. Python WIA Automation (IDispatch) kullanıyor; Rust'ta yerel arayüz daha temiz |
| JPEG/PNG/TIFF | `image` 0.25 (okuma + JPEG yazma), `png` 0.18, `tiff` | dpi: JFIF yoğunluğu, PNG pHYs, TIFF XResolution |
| TIFF Group 4 (1-bit) | `fax` | saf Rust CCITT G4 kodlayıcı |
| PDF yazma | `pdf-writer` | resim başına bir sayfa, DCT / Flate / CCITT filtreleri; PDF Touch+'ın `lopdf`'i okuma içindi, burada yalnızca yazılıyor |
| Sıkıştırma | `miniz_oxide` | PDF Flate akışları |
| Exe ikonu | `winresource` (build.rs) | `assets/app/scanplus.ico` |

`chrono`, `rayon`, `numpy` karşılığı yok: zaman `GetLocalTime`, işlem döngüleri düz Rust.

## 4. Aşamalar (her aşama sonu: çalışan program + `Derle.bat` temiz + yerel commit)

**A0 — İskelet.** Workspace (resolver 3, edition 2024, PDF Touch+ lint'leri), `AGENTS.md`,
`docs/DURUM.md`, `docs/avare.md`, `Derle.bat` (fmt + clippy `-D warnings` + çökmeme denetimi +
test + release + kısayollar), `layers.rs`, ikonlar (`assets/icons`, ScanIt'ten, FatCow CC-BY),
boş Slint penceresi ve exe ikonu.

**A1 — Çekirdek modeller** (`scanplus-core`, `-print`, `-settings`). Python testleri
(`test_core.py`, `test_printing.py`, `test_settings.py`) Rust'a taşınır; karşılaştırma betikleri.

**A2 — Görüntü işleme** (`scanplus-raster`). `process.apply` zinciri, `angled`, `auto_crop`,
`from_preview` (LANCZOS), `scale_scan`, demo sayfası. Piksel karşılaştırma betiği.

**A3 — Dosya G/Ç** (`scanplus-io`). Dört biçim, tek/çok sayfa, TIFF sıkıştırma seçenekleri,
dpi, Open... için okuma. Çıkan dosyalar Pillow ile açılıp karşılaştırılır.

**A4 — Tarayıcılar** (`scanplus-canon`, `scanplus-device`). Önce Demo, sonra Canon protokolü
(sahte port ile `test_canon.py`'nin karşılığı, komut baytları Python ile birebir), sonra gerçek
USB, en son WIA. Gerçek tarama **kullanıcının cihazında, kullanıcı tarafından** denenir; tarama
görüntüsü ekrana/çıktıya basılmaz.

**B1 — Kabuk.** Üç sütunlu yerleşim (solda Input + açılır Filter/Crop/Color, altta Prescan çubuğu;
ortada görünüm + araç çubuğu; sağda grup listesi + kartlar), menüler `Action` listesinden, durum
çubuğu, ayar deposu (ScanIt'in QSettings'ini ilk açılışta devralır), hata günlüğü
(`%LOCALAPPDATA%\Scan+\scanplus.log`), `--demo`.

**B2 — Önizleme ve tarama.** Prescan / Full scan, dpi menüsü, tarama iş parçacığı, ilerledikçe
gösterim, Abort (taranan kısım saklanır), mm kırpma çerçevesi, zoom, Select/Hold/Measure/Straighten.

**B3 — Gruplar ve kartlar.** Anne/çocuk kartlar, + düğmeleri, grup filtresi, Select all/none,
sürükleyerek sıralama, kart menüsü (Copy | Save... | Print... | Open with Paint | Open...),
Undo/Redo anlık görüntüleri, File > Close.

**B4 — Cetveller ve hassas döndürme.** Ruler / override / percent, Resize Picture to Ruler,
açı menüsü.

**B5 — Save sayfası, SaveDialog, Settings penceresi.**

**B6 — Yazdırma.** PDF Touch+'ın Slint Print penceresi + GDI yazdırma taramalara uyarlanır
(gerçek boyut, n-up, aralık, sürücü özellikleri).

**B7 — Paketleme ve cila.** Release exe + ikon, Help > About (FatCow ve Slint atfı), kısayollar,
Python ile yan yana görsel karşılaştırma turu, maliyet ölçümü (`DURUM.md > Maliyet`).

**B8 — (isteğe bağlı) Denetçi.** Qt'nin `--inspect` karşılığı Slint'te yok; ya basit bir
"öğe adı + kaynak satırı" katmanı yazılır ya da bilinçli sapma olarak bırakılır.

## 5. Avare işler (daha az yetenekli ajanlara)

Kurallar PDF Touch+ `docs/avare.md` ile aynı: işi önce commit'le üstlen, yalnızca listelenen
dosyalara dokun, Slint dosyalarına ve `Cargo.lock`'a dokunma, testsiz iş bitmiş sayılmaz.
Ana oturum: Slint arayüzü, tarayıcı arka uçları, iş parçacıkları, Pillow algoritmaları.

- Python testlerinin Rust'a çevrilmesi (modül modül): `test_core.py`, `test_printing.py`,
  `test_settings.py`, `test_canon.py` (sahte port ile).
- Karşılaştırma betikleri + Rust dökümcüleri (`examples/dump_*.rs`): model, rulers, tone_curve,
  clip/stretch, dosya adı kuralları, yazdırma yerleşimi, Canon komut baytları.
- `scanplus-settings`: Python `Setting`/`AdjustSetting`/`PrintSetting` adlarının enum'a dökülmesi.
- `scanplus-print`: `pdftouch-print`'ten kopyalayıp ScanIt `printing.py` farklarına uyarlama.
- Demo tarayıcının `render_sheet`'i (numpy → düz Rust) + piksel karşılaştırma.
- dpi meta yazıcıları (JFIF / pHYs / TIFF etiketleri) ve testleri.
- İkon listesi (`icons.rs`'in ScanIt'teki 38 ikona göre üretilmesi), About/lisans metinleri.
- `Derle.bat` uyarlaması, `tools/README.md`, maliyet sayımı.

## 6. Kararlar

Verilenler (2026-10-25): arayüz **Slint**; exe **`Scan+.exe`**; kurallar PDF Touch+'ın öncelik
sıralı sistemi; ikonlar Python sürümünden. Açık olanlar `ASAMALAR.md > Açık kalemler`'de.
