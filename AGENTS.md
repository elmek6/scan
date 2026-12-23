# Scan+ — ajan talimatları (tek kaynak; her oturumda ve her agent'ta okunur)

VueScan benzeri, Windows için masaüstü tarama programının **Rust sürümü**.
`C:\DEPO-1\FIXED\pl\Phyton\ScanIt` içindeki Python/PySide6 sürümünün (ScanIt) yeniden
yazımı: **aynı özellikler, aynı görünüm**, tek exe, Python'suz, Qt'siz. Kardeş proje
`..\PDF Touch+` aynı usulle yazıldı; çalışma kuralları oradan alındı.

`.claude/CLAUDE.md` yalnızca bu dosyayı içe aktarır. **Talimatı yalnızca burada düzenle.**

## Okuma sırası

1. **Bu dosya** (kurallar, öncelik, katmanlar, değişmezler).
2. **`ASAMALAR.md`** (kökte): hangi aşamadayız, ne bitti, ne kaldı, süreler, açık kalemler.
3. `docs/KALAN.md`: sıradaki işlerin listesi; `docs/pdftouch-notlari.md`: PDF Touch+'tan
   alınacak hazır parçalar (karmaşık bir işe başlamadan önce bak).
4. `docs/PLAN.md`: mimari, kütüphaneler, aşamaların içeriği.
5. `docs/avare.md`: paralel (yabancı) agent'lara verilen küçük işler ve onların kuralları.
6. `tools/README.md`: Python ile karşılaştırma betikleri (güvenlik ağı).

## Öncelik sırası (çatışmada üstteki kazanır)

1. **Kullanıcının verisi ve sınırları.** Tarama görüntüsü kişiseldir; proje klasörü dışına
   izinsiz çıkılmaz, Python klasörüne yazılmaz.
2. **Asla çökme.** Bozuk resim dosyası, tarayıcıdan gelen bozuk cevap, kopan USB programı
   düşüremez; hata `Result` ile döner ve kullanıcıya sebebiyle gösterilir.
3. **Değişmezler** (aşağıda). Bozulursa hiçbir özellik değerli değildir.
4. **Python ile aynı sonuç.** Rust çekirdek Python çekirdekle aynı davranır (piksel, bayt,
   dosya adı); sapma yalnızca `ASAMALAR.md > Bilinen sapmalar`'a yazılırsa kabul edilir.
5. **Katman kuralı** ve tip güvenliği (aşağıda).
6. Görünüm ve cila. Görsel ölçüt **Python ScanIt'in kendisidir**.

## Katmanlar (`crates/scanplus-app/tests/layers.rs` zorlar; `Derle.bat` içinde koşar)

Bir crate yalnızca **kendinden alt** katmandaki crate'lere bağlanabilir. Yeni crate eklemek
kullanıcı kararıdır; ekleyen kişi test dosyasındaki tabloyu ve bu tabloyu günceller.

| Katman | Crate | İçerik (Python karşılığı) | Dış bağımlılık |
|---|---|---|---|
| L0 | `scanplus-core` | `model`, `rulers`, `session` kuralları, `output` dosya adları | **yok** |
| L0 | `scanplus-canon` | Canon iClass protokolünün saf kısmı (`canon_iclass.py`, port trait'i üstünde) | **yok** |
| L0 | `scanplus-print` | yazdırma yerleşim aritmetiği (`core/printing.py`) | **yok** |
| L0 | `scanplus-settings` | tipli ayar anahtarları (`ui/settings.py`) | **yok** |
| L1 | `scanplus-raster` | resim tipi + Pillow algoritmaları (`process.apply`, `angled`, `auto_crop`, LANCZOS, demo sayfası) | **yok** (yalnızca `scanplus-core`) |
| L2 | `scanplus-io` | JPEG/PNG/TIFF/PDF yazma, resim okuma (`output.py`) | `image`, `png`, `tiff`, `fax`, `pdf-writer`, `miniz_oxide` |
| L2 | `scanplus-device` | `Scanner`/`Backend`, Demo, USB portu, WIA (`scanner.py`, `fake.py`, `usbscan.py`, `wia.py`) | `windows-sys`, `windows` |
| L4 | `scanplus-app` | arayüz: yalnızca burası iced bilir | `iced`, `png` (ikonlar), `rfd`, `clipboard-win`, `windows-sys`, `winresource` |

Kurallar:
- **L0 hiçbir crate'e bağlanmaz; `scanplus-raster` yalnızca `scanplus-core`'a** (test zorlar).
  Pillow'un algoritmaları elle yazılır; Python ile aynı pikseli vermenin tek yolu budur.
- **Arayüz kütüphanesi (`iced`, `rfd`) yalnızca L4'te.** Aşağıda hiçbir şey çizim bilmez.
- L4'ün içinde de aynı ayrım: `action`, `pane`, `gesture`, `session` gibi modüller çizim bilmez.
  `window.rs` pencerenin düz verisi (`MainWindow`) ve mesajları (`Message`); `desk.rs` + `events.rs`
  mantık; `*view.rs` ve `popups.rs` yalnızca çizer; `app.rs` programı çalıştırır. Ortak kontroller
  `widgets.rs`, renk ve biçim `look.rs`: sayfalar kendi kontrolünü yazmaz.
- **Görünüm penceresiz denenir:** testler `headless.rs` ile sayfaları PNG'ye çizer
  (`%TEMP%\scanplus-pictures`, `SCANPLUS_PICTURES` ile başka klasör); değişen sayfanın resmine bak.
- **Her şey bir komut:** kullanıcıya görünen her davranış `Action` verisidir (etiket, ipucu,
  tuşlar, ikon, `Availability`). Menü, araç çubuğu ve kısayol aynı listeden okunur.
  Programatik çağrı hiçbir zaman diyalog açmaz.

## Kullanıcı kararları (tartışmaya kapalı; yalnızca kullanıcı değiştirir)

1. **Python projesi olduğu gibi kalır**: çalışan yedek, yalnızca **okunur**. PyO3 köprüsü yok.
2. **Arayüz: saf Rust, iced 0.14** (2026-12-23; önceki karar Slint'ti, kardeş proje PDF Touch+
   gibi iced'e taşındı). Slint ve egui kullanılmaz. Dosya pencereleri `rfd`.
3. **Exe adı `Scan+.exe`** (2026-10-25). Cargo ikilisi `scanplus` (crate adında `+` olamaz);
   `Derle.bat` onu `portable\Scan+.exe` olarak kopyalar, kısayollar onu açar.
   Pencere başlığı ve ürün adı "Scan+".
4. **Aşamalı**: her aşama sonunda çalışan program + yerel commit. Uzak depo: `origin` = github.com/elmek6/scan (herkese açık); push yalnızca kullanıcı isteyince.
5. Bir parça bilinçli olarak sonraya bırakılabilir; bırakılan şey `ASAMALAR.md > Açık kalemler`'e
   yazılır, sessizce unutulmaz.

## Çalışma kuralları

- Kullanıcıyla **Türkçe** konuş. Arayüz dili **basit İngilizce**; commit mesajları Türkçe.
  Raporları sohbette ver, harici sayfa/doküman açma.
- Bir mesajda hem soru hem iş listesi varsa ikisini de yap; işleri sormadan beklemeye alma.
- **Asenkron/arka plan işe (derleme, test, taranan program, agent, vb.) azami süre koy** (örnek:
  5 dakika); süre dolup cevap gelmediyse takılı kalmış olabileceğini düşün, durumu kontrol et
  (iş listesi/log), gerekirse sonlandır. Sonsuz beklemede kalma.
- **Açtığın pencereyi (uygulama penceresi, tarayıcı sekmesi, vb.) iş bitince kapat.**
- **Proje klasörü dışına izinsiz erişme.** İzinli tek istisna: Python sürümünü **okumak**.
  Kardeş proje `..\PDF Touch+` yalnızca okunur (parça kopyalamak için).
- **Kişisel veri:** tarayıcı camındaki belge kişiseldir. Gerçek tarama görüntüsü ekrana/çıktıya
  basılmaz, depoya girmez (`.gitignore`: `/ss/`, `tests/data/`), ekran görüntüsünde yer almaz.
  Denemeler `--demo` tarayıcıyla yapılır; örnek resim gerekiyorsa **kodla üretilir**.
- Tam ekran görüntüsü alma; yalnızca uygulamanın kendi penceresi.
- `vuescan.exe` yalnızca davranış/arayüz referansı: kodunu, kaynaklarını, ikonlarını kopyalama.
  Canon protokolü SANE `pixma_imageclass.c`'den öğrenildi (GPL): kod kopyalanmaz.
- Her tamamlanmış adımdan sonra `Derle.bat` (ya da aşağıdaki komutlar) + **yerel git commit**.
- İkonlar: FatCow Farm-Fresh (CC-BY 3.0), `assets/icons/<ad>{,-24,-16}.png`; atıf
  `assets/icons/LICENSE.txt` ve Help > About'ta. İnternetten indirme yok; yeni ikonu kullanıcı koyar.
- **Tip güvenliği:** string anahtar yok. Sabit küme → `enum`, çok değer → `struct`, enum'a bağlı
  veri → metot. String yalnızca dış biçimlerde: dosya biçimi etiketleri, WIA GUID'leri, kayıt
  defteri/ayar dosyası adları.
- Köke yeni dosya koyma (`AGENTS.md`, `ASAMALAR.md`, `Derle.bat`, `Cargo.toml/.lock`,
  `.gitignore` ve `Derle.bat`'ın ürettiği kısayollar ile `portable/` dışında). Geçici dosyalar scratchpad'e.
- Belgelerde **bayatlayan sayı yazma**: test sayısını `Derle.bat` söyler; gerekiyorsa tarih ver.
  Biten işin anlatısı `ASAMALAR.md`'de **tek satır**; ayrıntı commit'te.
- Çok satırlı Python betiğini Bash heredoc'una gömme: scratchpad'e Write ile yaz, çalıştır.
  Python'da dosya okurken `encoding='utf-8'` ver.

## Çökmeme kuralları (ikinci öncelik)

- Üretim kodunda `unwrap()`, `expect()`, `panic!`, `unreachable!`, girdiye bağlı dizi indeksi
  **yok**: `get()`, `?`, `Result`. Testlerde serbest. `Derle.bat` ilk dördünü yakalar.
- **Girdi düşmandır:** resim dosyası, USB cevabı, WIA değerleri, ayar dosyası bozuk olabilir.
  Boyutlar sınırlı mı (en büyük piksel sayısı), sayılar sonlu mu, taşma var mı diye bak.
- `unsafe` yalnızca Windows FFI sınırında (`scanplus-device`, L4'te yazdırma/pano/ekran çalışma alanı),
  `unsafe_op_in_unsafe_fn = deny`, her `unsafe` bloğun üstünde neden güvenli olduğu yazar.
- Bozuk girdi bulursan **regresyon testini** ilgili alanın test dosyasına ekle.

## Korunması ZORUNLU değişmezler (Python sürümünde acıyla kazanıldı)

1. **Resimler yerinde değiştirilmez.** Her işlem yeni resim üretir (`Arc` ile paylaşılır).
   Undo/Redo anlık görüntüsü buna dayanır.
2. **Birimler.** Kırpma, alan ve cetveller **mm**; piksele yalnızca tarayıcı sınırında ve
   seçilen dpi'de çevrilir. Önizleme tüm yatak, düşük dpi.
3. **Siyah-beyaz** için tarayıcıdan gri istenir, eşik yazılımda uygulanır.
4. **Her tarama kendi ayarlarını taşır** (Python `RawScan.settings`); filtre değişikliği yalnızca
   işaretli taramalara (işaret yoksa gösterilene) ve yalnızca değişen ayarla uygulanır.
5. **Abort taranan kısmı saklar**; yarıda kalan taramanın altı beyaz kâğıtla doldurulur
   (`to_height`), biten taramada doldurma yok. Hiç satır gelmediyse "iptal" döner.
6. **Canon cihazı:** uykudaki cihaz ilk komutu yutar (zaman aşımıyla tekrar), taramadan sonra
   BUSY beklenir; komut baytları Python ile **birebir** aynıdır (karşılaştırma betiği).
7. **String anahtar yasağı** ve **kişisel veri** (yukarıdaki kurallar).

## Bir aşama ne zaman "bitti" sayılır

1. `Derle.bat` baştan sona temiz (fmt + clippy `-D warnings` + çökmeme denetimi + test +
   release + **katman testi**).
2. Aşamanın getirdiği davranışlar testli; arayüz komutları `Availability::Ready`.
3. Python karşılığı olan her davranış için karşılaştırma betiği `FARK YOK` diyor (ya da sapma
   `ASAMALAR.md > Bilinen sapmalar`'da).
4. `ASAMALAR.md` güncel: aşama satırı (durum, commit, harcanan süre), "Sıradaki iş".
5. Program gerçekten açılıp denendi (arayüz işinde pencere `--demo` ile denenir).

## Paralel agent'lar

`docs/avare.md` kuralları geçerlidir: iş önce commit'le üstlenilir, yalnızca işin "Dokunulacak
dosyalar" listesine dokunulur. Ana oturumun dosyalarına (L4, `Cargo.toml`, `Cargo.lock`,
`Derle.bat`, `AGENTS.md`, `ASAMALAR.md`) avare agent dokunmaz.

## Çalıştırma

```
Derle.bat                                # kullanıcı bunu çift tıklar (hepsini yapar)
cargo test                               # Rust testleri (katman testi dahil)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```
Kullanıcı komut satırı kullanmıyor: her değişiklikten sonra `Derle.bat` çalışmalı; hiçbir yerde
tuş beklemez (`pause` eklenmez). Ajan otomatik çalıştırırken Bash'te tam yolla
`cmd //c 'C:\DEPO-1\FIXED\pl\Rust\Scan+\Derle.bat' --qe < /dev/null` kullanır (yeni pencere
açılmaz; `"Derle.bat --qe"` tek tırnak içinde bulunamıyor, `< nul` Bash'te yok). `cargo` PATH'te değilse:
`$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`. Uzun komutlara `timeout` ver.

## Klasör düzeni

```
AGENTS.md             # bu dosya (tek talimat kaynağı); .claude/CLAUDE.md buna işaret eder
ASAMALAR.md           # nerede kaldık: aşamalar, süreler, açık kalemler, sapmalar, maliyet
Derle.bat             # kullanıcının çift tıkladığı tek giriş
Cargo.toml / .lock    # workspace (resolver 3, edition 2024, paylaşılan lint'ler)
portable/             # Derle.bat üretir: Scan+.exe + VCRUNTIME140.dll + lisanslar, kopyalanınca çalışır (git dışında)
crates/               # katmanlar yukarıdaki tabloda
docs/                 # PLAN.md (mimari), avare.md (yabancı agent işleri)
tools/                # Python ile karşılaştırma betikleri
assets/icons/         # FatCow ikonları + LICENSE.txt
assets/app/           # program ikonu (scanplus.ico/png: Python sürümünün ikonu, build.rs gömer)
```
