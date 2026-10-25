# Scan+ — aşamalar ve durum

> **Şu an:** A1 bitti ✅ · **Sıradaki:** A2 (görüntü işleme)
> **İlerleme:** `██░░░░░░░░░░` 2 / 12 aşama · ~5 / 56 saat (B8 isteğe bağlı, sayılmadı) · avare: AV-1, AV-2, AV-3 bitti
> Son güncelleme: 2026-10-25

Yeni oturuma yazılacak tek cümle: «`ASAMALAR.md`'yi oku ve "Sıradaki iş"ten devam et.»
(`.claude/CLAUDE.md` `AGENTS.md`'yi kendiliğinden yükler.)

## Aşamalar

Süreler **tahmindir** (ajan çalışma süresi + senin denemen); biten aşamada gerçek süre yazılır.
Ölçü: PDF Touch+ (~8.000 satır Python) 9 günde ~126 commit ile bitti; ScanIt ~4.900 satır,
ama arayüzü ve tarayıcı tarafı daha ağır.

| | Aşama | İçerik | Tahmin | Gerçek | Commit |
|---|---|---|---:|---:|---|
| ✅ | **A0** iskelet | workspace, 8 crate, katman testi, `Derle.bat`, kurallar, ikonlar, boş Slint penceresi | 1 sa | ~2 sa | (bu commit) |
| ✅ | **A1** çekirdek modeller | `model`, `rulers`, `session` kuralları, dosya adları; ayarlar (AV-1), yazdırma (AV-2) | 3 sa | ~3 sa | (bu commit) |
| ⏳ | **A2** görüntü işleme | Pillow algoritmaları elle: levels, tone curve, blur, sharpen, eşik, döndürme, LANCZOS, auto crop | 6 sa | | |
| ⏳ | **A3** dosya yazma/okuma | JPEG / PNG / TIFF (LZW, ZIP, G4) / PDF, çok sayfa, dpi; Open... için okuma | 4 sa | | |
| ⏳ | **A4** tarayıcılar | Demo → Canon protokolü (AV-3) → gerçek USB → WIA | 8 sa | | |
| ⏳ | **B1** ana pencere | üç sütun, menüler, araç çubuğu, durum çubuğu, ayar deposu, hata günlüğü, `--demo` | 6 sa | | |
| ⏳ | **B2** önizleme ve tarama | Prescan/Full scan, dpi menüsü, iş parçacığı, canlı gösterim, Abort, kırpma, zoom, araçlar | 8 sa | | |
| ⏳ | **B3** gruplar ve kartlar | anne/çocuk kartlar, kart menüsü, sürükle-sırala, Undo/Redo, File > Close | 8 sa | | |
| ⏳ | **B4** cetveller | Ruler / override / percent, Resize Picture to Ruler, hassas döndürme | 4 sa | | |
| ⏳ | **B5** Save ve Settings | Save sayfası, SaveDialog, Settings penceresi | 3 sa | | |
| ⏳ | **B6** yazdırma | PDF Touch+'ın Print penceresi + GDI yazdırma, taramalara uyarlanmış | 3 sa | | |
| ⏳ | **B7** paketleme | dağıtım klasörü, About, Python ile yan yana görsel tur, maliyet ölçümü | 2 sa | | |
| ⏸ | **B8** denetçi | `--inspect` karşılığı (isteğe bağlı) | 3 sa | | |

✅ bitti · 🔄 sürüyor · ⏳ bekliyor · ⏸ isteğe bağlı

## Sıradaki iş

**A2 (`scanplus-raster`):** Pillow algoritmalarının birebir kopyası: `process.apply` zinciri
(convert, invert, balance, levels, descreen, sharpen, eşik), `angled` (BICUBIC affine), LANCZOS
resize (`from_preview`/`scale_scan`), `to_height`, `auto_crop`, demo sayfası (`fake.render_sheet`).
`scanplus-core`'daki `Adjustments`/`angled_size`/`tone_curve`/`clip_points`/`stretch` zaten hazır;
raster bunları kullanıp resme uygular. `test_core.py`'nin resimli testleri (apply/rotasyon/balance/
sharpen/auto_crop/demo) + piksel karşılaştırma betiği (`tools/karsilastir_raster.py`).

## Devir notu (sonraki oturum için, 2026-10-25)

- A0 ve A1 bitti, `Derle.bat` baştan sona temiz (fmt, clippy, çökmeme denetimi, katman testi,
  tüm crate testleri, release, dağıtım, kısayollar).
- **Derle.bat'ı ajan çalıştırırken:** Bash'te `cmd //c 'C:\DEPO-1\FIXED\pl\Rust\Scan+\Derle.bat' --qe < /dev/null`.
  Program artık `Start-Process` ile açılıyor; eskiden `start` ile açılınca konsolun çıktı kanalını
  devralıyor, ajanın komutu program kapanana kadar bitmiyordu (çıktı görünmüyordu).
- Önbelleksiz ilk derleme uzun: dev clippy + test ~15 dk, release ayrıca birkaç dakika; sonrakiler
  saniyeler. `Cargo.lock` PDF Touch+'tan kopyalandı (Slint 1.18.1 aynı sürüm, çevrimdışı derlenir).
- Katmanlar planından bir fark: `scanplus-raster` L1'e çıktı (`Adjustments`/`ColorMode` için
  `scanplus-core`'a bağlanacak; dış crate yok), `scanplus-io` ve `scanplus-device` L2.
  `tests/layers.rs` bunu zorluyor (`NO_OUTSIDE`).
- **A1'de ne yapıldı:** `scanplus-core` artık `model` (Rect mm + `to_pixels`/`clamped`,
  ColorMode/BackendKind/Source, Capabilities, DeviceInfo, ScanRequest, `dpi_text`), `rulers`
  (Turn, RulerKind, Ruler, `band_px`), `process`'in resimsiz kısmı (Rotation,
  `turned_right`/`turned_left`/`flipped_upside_down`/`oriented`, ColorBalance, Sharpen,
  `Adjustments`, ince döndürme geometrisi `angled_size`/`angled_point`/`unangled_point`/
  `reangled`/`normal_angle`/`turn_to`, `tone_curve`, `clip_points`, `stretch`), `session`
  (`ScanSettings`/`request`, `Timestamp`/`stamp_name`, `estimated_size`) ve `output` (FileType,
  TiffCompression, OutputOptions, `next_path`/`free_path`/`file_paths`) modüllerini içeriyor.
  Resme bağlı kısımlar (apply, angled'in resim kısmı, levels_points, finish, crop_preview,
  from_preview, auto_crop, save_pages) kasıtlı olarak A2/A3'e bırakıldı — core'da yalnızca saf
  matematik/mantık var. `Timestamp` Python'un `datetime`'ına karşılık: core'da saat kaynağı yok
  (dış bağımlılık yasağı), çağıran taraf (ileride `scanplus-device`/`-app`) `GetLocalTime`'dan
  doldurup verir.
  `tools/karsilastir_core.py` + `crates/scanplus-core/examples/dump_core.rs` → `FARK YOK (11804 vaka)`.
  Testler modül içi `#[cfg(test)]` (diğer crate'lerdeki `tests/*.rs` yerine; aynı davranışı
  kapsıyor, iskelet daha küçük kaldığı için ayrı dosyaya bölünmedi).
- Yabancı agent'lar aynı klasörde çalışıyor: commit'te `git add` yalnızca kendi dosyalarınla;
  avare işlerinin dosyalarına (`crates/scanplus-print`, `crates/scanplus-canon`, `tools/`) dokunma.
- Sıradaki: A2 (aşağıda). Yeni avare iş yok; AV-1/2/3 bitti.

## Avare işler (yabancı agent'lar)

Ayrıntı ve kurallar: `docs/avare.md`. Ajana yazılacak: «`docs/avare.md`'yi oku ve AV-n'i yap.»

| İş | Konu | Zorluk | Durum |
|---|---|---|---|
| AV-1 | `scanplus-settings`: ayar anahtarları | kolay | **bitti** (`f8506e2`, `FARK YOK (40 anahtar)`) |
| AV-2 | `scanplus-print`: yazdırma yerleşimi | orta | **bitti** (`226e26e`, `FARK YOK (3840 vaka)`) |
| AV-3 | `scanplus-canon`: protokolün saf kısmı | orta | **bitti** (`48cd35b`, `FARK YOK (791 vaka)`) |

## Biten işler (tek satır; ayrıntı commit'te)

- 2026-10-25 · plan (`docs/PLAN.md`), git deposu.
- 2026-10-25 · A0: workspace (8 crate, katman testi), `Derle.bat` (`Scan+.exe`), `AGENTS.md`,
  avare kuralları, FatCow ikonları + program ikonu, boş Slint penceresi. Pencere açıldı (kullanıcı gördü).
- 2026-10-25 · AV-1 (yabancı agent): `scanplus-settings` anahtarları + değer okuyucuları,
  `tools/karsilastir_ayarlar.py` → `FARK YOK (40 anahtar)` (ana oturumda yeniden çalıştırıldı).
- 2026-10-25 · AV-2 (yabancı agent): `scanplus-print` yazdırma yerleşimi (gerçek boyut/ölçek,
  n-up, kopya sırası, baskı pikseli), `tools/karsilastir_yazdirma.py` → `FARK YOK (3840 vaka)`.
- 2026-10-25 · AV-3 (yabancı agent): `scanplus-canon` protokolünün saf kısmı (komut paketleri,
  CanonError, model tablosu, tarama parametreleri), `tools/karsilastir_canon.py` → `FARK YOK (791 vaka)`.
- 2026-10-25 · A1: `scanplus-core` çekirdek modelleri (model, rulers, process'in resimsiz kısmı,
  session, output), `tools/karsilastir_core.py` → `FARK YOK (11804 vaka)`.

## Kullanıcı kararları

- 2026-10-25: arayüz **Slint** (egui yok); exe **`Scan+.exe`**; çalışma kuralları PDF Touch+'ın
  öncelik sıralı sistemi (`AGENTS.md`); ikonlar Python sürümünden.

## Açık kalemler

Bilinçli bırakılanlar ve verilmemiş kararlar. Kapanan kalem buradan silinir.

- **Karar bekliyor:** Slint lisansı (GPLv3 ya da royalty-free masaüstü), About'a atıf girer.
- **Karar bekliyor:** ScanIt'in ayarları (kayıt defteri `HKCU\Software\ScanIt\ScanIt`) ilk
  açılışta devralınsın mı? (PDF Touch+'ta devralınıyor.)
- **Varsayılan (değiştirilebilir):** pencere Windows'un kendi çerçevesiyle (ScanIt gibi); PDF
  Touch+'taki kendi çizilen başlık çubuğu yok.

## Bilinen sapmalar (Python'dan)

(henüz yok)

## Maliyet (geçişin ölçümü)

| Tarih | Rust `src/` satır | Rust test satır | Release exe | Release derleme |
|---|---:|---:|---:|---:|
| 2026-10-25 (A0) | iskelet (+ AV-1: 250) | katman testi (+ AV-1: 121) | 12,6 MB (`Scan+.exe`, boş pencere) | ilk dev derleme ~15 dk |
