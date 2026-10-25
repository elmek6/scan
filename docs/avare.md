# Avare işler: yabancı (paralel) agent'lara verilen küçük işler

Bu dosya **ana oturumun yolunu kesmeyen** işleri tutar. Her iş tek başına anlaşılır, tek başına
doğrulanır ve tek bir commit'le kapanır. Arayüz (Slint, `scanplus-app`) buraya girmez.
Bir iş bitince satırı buradan silinir ve `ASAMALAR.md`'ye ana oturum tek satır yazar.

## Sana verilen iş

Kullanıcı sana bir iş numarası verdi (örn. "AV-2'yi yap"). Yalnızca o işi yap. Numara verilmediyse
listedeki ilk `Durum: boş` işi al. Bir oturumda **tek iş**.

## Kurallar (zorunlu; biri bozulursa iş geçersiz sayılır)

### Okuma
1. Önce `AGENTS.md`'yi (öncelikler, değişmezler, kod kuralları) sonra bu dosyayı oku. İşin Python
   karşılığını **baştan sona oku**; tahminle yazma.
2. Türkçe konuş; commit mesajı Türkçe; kod içi yorumlar ve arayüz metni basit İngilizce.

### Ana oturumla çakışmamak için
3. **İşi üstlendiğini önce commit et:** işinin satırında `Durum: boş` → `Durum: alındı (AV-n)`,
   yalnızca bu dosyayı commit et. Satır zaten `alındı` ise o işe girme.
4. **Yalnızca işin "Dokunulacak" listesindeki dosyalara dokun.** Başka bir dosyayı değiştirmen
   gerekiyorsa (örn. `Cargo.toml`, başka crate) **durma, işi bırak**: `Durum: boş`a çevir,
   "Takıldı" satırına iki cümle yaz, commit et.
5. Asla dokunma: `crates/scanplus-app/**` (arayüz), kök `Cargo.toml`, `Cargo.lock`, `Derle.bat`,
   `AGENTS.md`, `ASAMALAR.md`, `.gitignore`, `.claude/`, `assets/`, başka işin dosyaları.
   **Yeni bağımlılık ekleme** (L0 crate'leri hiçbir crate kullanamaz; katman testi düşer).
6. Aynı klasörde ana oturum da çalışıyor. Git'te:
   - `git add` ile **yalnızca kendi dosyalarını adıyla** ekle. `git add -A`, `git add .`,
     `git commit -a` **yasak**.
   - `git stash`, `git reset`, `git checkout -- <dosya>`, `git restore`, `git clean`, `git rebase`,
     dal değiştirme **yasak**. Başkasının değişikliğini geri alma, biçimlendirme.
   - Push yok, uzak depo yok.
7. Denetimleri **yalnızca kendi crate'in için** çalıştır (ana oturumun yarım işi seni bağlamaz):
   ```
   cargo fmt -p <crate> --check
   cargo clippy -p <crate> --all-targets -- -D warnings
   cargo clippy -p <crate> --lib -- -D warnings -D clippy::unwrap_used -D clippy::expect_used -D clippy::panic -D clippy::unreachable
   cargo test -p <crate>
   ```
   `cargo fmt` (düzeltme) da yalnızca `-p <crate>` ile. `cargo` PATH'te değilse:
   `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`. `Derle.bat`'ı çalıştırma (programı
   kapatıp açar, kullanıcının işini böler).

### Sınırlar
8. Proje klasörü dışına çıkma. Tek istisna Python sürümünü **okumak**:
   `C:\DEPO-1\FIXED\pl\Phyton\ScanIt\src` (ve kopyalama için `..\PDF Touch+`'ı okumak).
   Python klasörüne **yazma**, orada `pytest` çalıştırma (önbellek yazar); Python kodunu
   karşılaştırma betiğinden `sys.path` ile içe aktarıp çağırmak serbest.
9. İnternetten bir şey indirme. Örnek veri gerekiyorsa **kodla üret**. Gerçek tarama görüntüsü
   kullanma, basma, kopyalama.

### Kod
10. `AGENTS.md`'nin kod kuralları: string anahtar yok (sabit küme → `enum`, çok değer → `struct`);
    üretim kodunda `unwrap/expect/panic!/unreachable!` ve girdiye bağlı dizi indeksi yok
    (`get()`, `?`, `Result`); her `pub` öğenin `///` belgesi var (`missing_docs`).
11. Python'la **aynı sonuç**: aynı adlar (Rust biçiminde), aynı sınır durumları, aynı yuvarlama.
    Bilerek farklı yaptığın her şeyi commit mesajına "Sapma:" diye yaz.
12. Python testlerinin karşılığı `crates/<crate>/tests/<ad>.rs`'e gelir; her Python testi için en
    az bir Rust testi, adı Python testinin adına benzer.
13. Karşılaştırma betiği istenen işlerde: `tools/karsilastir_<ad>.py` + Rust tarafı
    `crates/<crate>/examples/dump_<ad>.rs`. Betik aynı vakaları iki tarafa verip çıktıları satır
    satır karşılaştırır ve sonunda `FARK YOK` ya da farkları basar. Elle kopyalanmış beklenen
    değer karşılaştırma sayılmaz. Biçim `tools/README.md`'de.

### Bitirme
14. Bitmeden önce 7. maddedeki dört komut temiz ve (varsa) betik `FARK YOK` diyor.
15. Tek commit: `AV-<n>: <tek satır>` + gövde (ne yapıldı, sapmalar) + `Doğrulama:` satırı
    (komutlar ve sonuç). Aynı commit'te bu dosyadaki satırını `Durum: bitti` yap.
16. Takılırsan uydurma: işi `Durum: boş`a çevir, "Takıldı"ya iki satır yaz, commit et, dur.

## İşler

### AV-1: `scanplus-settings`: ayar anahtarları · kolay · Durum: alındı (AV-1)

Python: `src/scanit/ui/settings.py`, `tests/test_settings.py` (`test_key_names_and_old_values`).
Üç enum: `Setting`, `AdjustSetting`, `PrintSetting`; Python'daki üyelerin hepsi, aynı sırada.
Her birinin `stored_name()` metodu Python'daki saklanan adı **birebir** verir (`Setting`
lowerCamelCase: `OPEN_SECTIONS` → `openSections`; `AdjustSetting` ve `PrintSetting` için
Python'daki `_generate_next_value_` kuralına bak). Ortak bir `trait SettingKey` (`stored_name`,
bütün üyeleri veren `ALL`). Saklanan metinden değer okuyan saf yardımcılar (Python'daki `get_flag`,
`get_int`, `get_float`, `get_enum` kuralları: "true"/"1" evet, okunamayan değer varsayılana döner).
Qt, kayıt defteri, dosya **yok**; `load_adjustments` bu işe girmez (arayüz tarafı yapacak).
`PDF Touch+\crates\pdftouch-settings` örnek alınabilir (okunur, kopyalanıp uyarlanabilir).
Karşılaştırma: `tools/karsilastir_ayarlar.py` bütün anahtarların adını iki taraftan alıp eşler.
**Dokunulacak:** `crates/scanplus-settings/src/**`, `crates/scanplus-settings/tests/**`,
`crates/scanplus-settings/examples/**`, `tools/karsilastir_ayarlar.py`, `tools/README.md` (yalnızca "Betikler" altına kendi paragrafın, Edit ile), `docs/avare.md`.

### AV-2: `scanplus-print`: yazdırma yerleşimi · orta · Durum: boş

Python: `src/scanit/core/printing.py` (Qt'siz), `tests/test_printing.py`'nin Qt'siz üç testi
(`test_select_scans`, `test_real_size_and_scaling`, `test_n_up_copies_and_print_pixels`).
Hepsi taşınır: `RangeMode`, `Scaling`, `PrintOptions`, `Placement`, `Sheet`, `size_points`,
`select_pages`, `grid`, `place`, `layout`, `with_copies`, `print_pixels`, `fmt_mm`.
Başlangıç olarak `PDF Touch+\crates\pdftouch-print\src\lib.rs` kopyalanıp ScanIt'in farklarına
göre uyarlanır (ScanIt'in `printing.py`'si PDFTouch'tan geldi ama sayfa yerine tarama ve dpi'ı var:
farkları satır satır karşılaştır). Kopyalanan dosyanın başına kaynak notu yaz.
Karşılaştırma: `tools/karsilastir_yazdirma.py`: tarama sayısı × aralık kipi × ölçek × n-up ×
kenar boşluğu × kopya çarpımı; float'lar ham bit (`f64::to_bits`) ya da 6 hane ile karşılaştırılır.
**Dokunulacak:** `crates/scanplus-print/src/**`, `crates/scanplus-print/tests/**`,
`crates/scanplus-print/examples/**`, `tools/karsilastir_yazdirma.py`, `tools/README.md` (yalnızca "Betikler" altına kendi paragrafın, Edit ile), `docs/avare.md`.

### AV-3: `scanplus-canon`: protokolün saf kısmı · orta · Durum: boş

Python: `src/scanit/core/canon_iclass.py` (yalnızca cihaza dokunmayan kısım),
`tests/test_canon.py` (`test_command_packet`, `test_answer_check`, `test_scan_param_block`,
`test_planar_to_rgb`). Taşınacaklar: `Cmd` ve `Status` enum'ları (değerleriyle), `Model`
(bilinen cihazlar: VID/PID, ad, yatak ölçüsü, dpi'lar; struct sabitleri), `checksum`,
`make_command`, `check_answer` (hata `enum CanonError { Busy, BadAnswer(..) , .. }` ile, panik
yok), `scan_param_block`, `planar_to_rgb` (düzlemsel RRGGBB satırları → iç içe RGB baytları,
`Vec<u8>`), satır genişliğinin 32'nin katına yuvarlanması gibi yardımcılar.
`Session` (uyandırma, BUSY bekleme, tarama döngüsü) ve `usbscan.py` **bu işe girmez**: bir
`Port` trait'i gerektiriyor, ana oturum yapacak. Kod kopyalamak yasak olan SANE'e bakma; tek
kaynak Python dosyası.
Karşılaştırma: `tools/karsilastir_canon.py`: her komut × birkaç veri bloğu için `make_command`
baytları (hex), `scan_param_block` dpi × alan × renk çarpımı (hex), bozuk/iyi cevaplar için
`check_answer` sonucu, rastgele (sabit tohumlu) düzlemsel veri için `planar_to_rgb`.
**Dokunulacak:** `crates/scanplus-canon/src/**`, `crates/scanplus-canon/tests/**`,
`crates/scanplus-canon/examples/**`, `tools/karsilastir_canon.py`, `tools/README.md` (yalnızca "Betikler" altına kendi paragrafın, Edit ile), `docs/avare.md`.

## Takıldı

(boş)
