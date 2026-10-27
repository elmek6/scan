# tools: Python ile karşılaştırma betikleri

Geçişin güvenlik ağı: Rust çekirdeği Python ScanIt'in çekirdeğiyle **aynı vakalarda aynı
sonucu** veriyor mu? Her betik iki tarafı da çalıştırıp çıktıları satır satır karşılaştırır.

## Biçim (her betik buna uyar)

- Ad: `tools/karsilastir_<alan>.py`; Rust tarafı `crates/<crate>/examples/dump_<alan>.rs`.
- Python tarafı ScanIt'i yalnızca **okur**: betiğin başında
  ```python
  import sys
  sys.dont_write_bytecode = True          # Python klasörüne __pycache__ yazılmasın
  sys.path.insert(0, r'C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src')
  ```
  Qt'ye (PySide6) bağlı modül içe aktarılmaz; gerekiyorsa o vaka karşılaştırmaya girmez ve
  nedeni betiğin başındaki "sözleşmeler" yorumuna yazılır.
- Vakalar betikte üretilir (çarpım ya da sabit tohumlu rastgele) ve Rust dökümcüsüne stdin'den
  satır satır verilir: `cargo run -q -p <crate> --example dump_<alan>`.
- Çıktı satırı: vaka numarası + sonuç. Float **ham bit** (`f64::to_bits` / `struct.pack('<d')`)
  ya da betikte yazan sabit hane sayısıyla; bayt dizileri hex; resimler piksel baytlarının
  SHA-256'sı ya da en büyük piksel farkı.
- Son satır: `FARK YOK (<n> vaka)` ya da ilk 20 fark + `<k> FARK`. Bilinen sapma varsa ayrıca
  sayılır ve `GERCEK FARK YOK` basılır; sapma `ASAMALAR.md > Bilinen sapmalar`'da yazılıdır.
- Geçici dosyalar scratchpad'e (ya da `tempfile`), depoya değil. Gerçek tarama görüntüsü yok.

## Betikler

`python tools/karsilastir_ayarlar.py` üç Python enum'undaki bütün anahtar adlarını Rust dökümcüsüyle
karşılaştırır; beklenen çıktı `FARK YOK (<n> anahtar)` biçimindedir.

`python tools/karsilastir_yazdirma.py` yazdırma seçimi, ölçekleme, n-up yerleşimi, kenar boşlukları,
kopyalar ve yazdırma çözünürlüğü kombinasyonlarını karşılaştırır; beklenen çıktı `FARK YOK (<n> vaka)` biçimindedir.

`python tools/karsilastir_canon.py` Canon protokolünün saf kısmını karşılaştırır: komut paketleri, cevap denetimi,
tarama parametreleri, düzlemsel satırlar, model tablosu ve blok okuma. Python tarafı gerçek `canon_iclass`
kodunu sahte bir porttan çalıştırır; beklenen çıktı `FARK YOK (<n> vaka)` biçimindedir.

`python tools/karsilastir_core.py` `scanplus-core`'un görüntüsüz kısmını karşılaştırır: `Rect` piksel/kırpma,
`dpi_text`, `Ruler` geometrisi ve etiketi, `tone_curve`/`clip_points`/`stretch`, ince döndürme (`angled_size`,
`angled_point`, `unangled_point`, `normal_angle`, `turn_to`), `turned_right`/`turned_left`/`flipped_upside_down`/
`oriented`, `ScanSettings.request`, `estimated_size`, `stamp_name`; beklenen çıktı `FARK YOK (<n> vaka)` biçimindedir.

`python tools/karsilastir_raster.py` `scanplus-raster`'ı karşılaştırır: renk dönüşümü, ters, renk dengesi,
seviyeler/parlaklık/kontrast/gama, eşik, bütün-tur döndürme, otomatik kırpma, demo sayfası (hepsi piksel
piksel, SHA-256 ile); Gauss bulanıklaştırma/keskinleştirme/ince döndürme (bicubic)/LANCZOS yeniden ölçekleme
kapsam dışı (gerçek evrişimle yazıldı, Pillow'un kutu-bulanıklaştırma yaklaşımıyla bit-bir aynı değil,
`ASAMALAR.md > Açık kalemler`). Beklenen çıktı `FARK YOK (<n> vaka)` biçimindedir.

`python tools/karsilastir_io.py` `scanplus-io`'nun yazdığı PNG/TIFF/JPEG dosyalarını Pillow ile açıp
karşılaştırır: PNG ve TIFF (renkli/gri) piksel piksel aynı olmalı; JPEG en büyük piksel farkıyla (kayıplı);
siyah-beyaz TIFF 8-bit gri olarak yazılıyor (Pillow'un paketli 1-bit Group4'u değil). Beklenen çıktı
`FARK YOK (<n> vaka)` biçimindedir.

`python tools/karsilastir_demo.py` demo tarayıcının tam yatak taramasını (`fake.DemoScanner`) karşılaştırır;
beklenen çıktı `FARK YOK (<n> vaka)` biçimindedir.

## Pencere deneme aracı

`tools/pencere.ps1` (ajanlar için): açık Scan+ penceresinin görüntüsünü alır (`shot`), ona tıklar
(`click`, `drag`, `wheel`, `move`) ya da tuş gönderir (`keys`). Koordinatlar pencere görüntüsündeki
pikseldir; kullanım betiğin başında. Yalnızca `--demo` tarayıcıyla, gerçek tarama yokken kullanılır.
