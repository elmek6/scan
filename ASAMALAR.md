# Scan+ — durum

Kurallar: `AGENTS.md`. Mimari: `docs/PLAN.md`. Son güncelleme: 2026-12-23.

**Sıradaki iş:** `docs/KALAN.md > Sıradaki yönetici ajan için`. Arayüz iced 0.14
üstünde; `iced` dalı `main`'e alındı. Pencere testi `tools/pencere.ps1`, penceresiz resim `headless.rs`.
USB/WIA gerçek donanım gerektirir, B8 isteğe bağlı.

## Aşamalar

| | Aşama | Commit | Tahmini sürem |
|---|---|---|---:|
| ✅ | A0 iskelet | `176d9c4` | |
| ✅ | A1 çekirdek modeller | `959579a` | |
| ✅ | A2 görüntü işleme (`scanplus-raster`), `karsilastir_raster.py` FARK YOK | `c70ec00` | |
| ✅ | A3 dosya yazma/okuma (`scanplus-io`), `karsilastir_io.py` FARK YOK | `27b5ffa` | |
| 🔄 | A4 tarayıcılar (`scanplus-device`) | demo bitti (`karsilastir_demo.py` FARK YOK); Canon USB bitti (MF4010 ile gerçek tarama denendi, 2026-12-12; takılan boru yazılımla toparlanıyor: `list_usb --recover`); WIA yok | `440867f` | |
| ✅ | B1 ana pencere kabuğu (üç sütun, menüler, araç çubuğu, ayar deposu) | `a7b672e` |
| ✅ | B2 önizleme ve tarama (prescan/scan iş parçacığında, dpi menüsü, mm kırpma kutusu, Find Originals) | `d2959b7` |
| ✅ | B3 gruplar ve kartlar (anne/çocuk kart, + ile kesme/yeniden tarama, grup filtresi, sürükleyerek sıralama, kart menüsü, Undo/Redo, Close) | `73277d8` |
| ✅ | B4 cetveller ve hassas döndürme (Measure, kalibrasyon, Resize Picture to Ruler, Straighten açı menüsü, cetvellerin dosyaya yakılması) | `4d357f4` |
| ✅ | B5 Save sayfası (sekmeler, klasör, dosya adları, Save As), kart menüsünden tek kart kaydetme, Settings, About | `e19903b` |
| ✅ | B6 yazdırma (Print penceresi, sayfa önizlemesi, sürücü özellikleri, GDI ile basma; Microsoft Print to PDF ile denendi) | `1241827` |
| ✅ | B7 cila: klavye kısayolları (menülerde de yazılı), Esc ile katman kapatma, Color/Mode ayarlarının saklanması | `463a0ae` |
| ✅ | B2+ kırpma kutusu tutamaçları/taşıma/gölge, Hold ile kaydırma, cetvel cm rakamları ve kaydırma hizası, zoom yüzdesi | `8b9d830` |
| ✅ | B2+ pencere ekranın çalışma alanına sığar, konumu/boyutu `settings.txt`'de saklanır | `ff0f546` |
| ✅ | B2+/B3 ipucu balonu, serbest zoom/kaydırma, kutu ok tuşları + karınca + ortada +, dönmüş önizleme, kart sürükleme — pencerede denendi (Add Pictures dpi, B5 dosya listesi denenmedi) | `de4bb2e` |
| ✅ | B4+ açı menüsünde dönmüş önizleme, cetvel etiketi cetvelin üstünde; ScanIt `adjust`/`print` ayarları devralınıyor; `tools/pencere.ps1` | `f060e93` |
| ✅ | B6+ Print: elle yüzde, Status/Type satırları, önizlemede sürükleyerek konum, sayfa sayfa basma + Esc ile durdurma (basma denenmedi) | `cb2ff14` |
| ✅ | C1 arayüz Slint'ten iced 0.14'e taşındı (bütün sayfalar; `--demo` ile pencerede denendi: tarama, kırpma, kart taşıma, cetvel, Straighten, Print önizlemesinde sürükleme, Save sayfası) | `b122b52`..`12d8934` (dal `iced`) | |
| ✅ | C2 iced pencere denemesi: kaydırma çubukları fareyle tutulur, Esc açılır listeyi kapatır, tekerlek + düğmesinin üstünde de zoom yapar, pencere kapandığı ekranda açılır | 2026-12-23 | |
| ✅ | C3 dağıtım klasörü kendi başına çalışır (`portable/`; VCRUNTIME140.dll exe'nin yanında), katman testinden Slint satırı kalktı | 2026-12-23 | |
| ✅ | C4 yazı PDF Touch+ gibi 14 px; Print penceresi onun işlevleriyle: önizlemede büyütme/kaydırma, tek/çift tarama, konum ve yüzde okları, basarken ilerleme penceresi (`sheetview.rs`) | 2026-12-23 | |
| ⏸ | B8 denetçi (isteğe bağlı) | 1 sa |
| | **B1-B7 toplam** | | **~9–13 sa** |

"Tahmini sürem": benim yazıp `--demo` ile kendi kendime deneyeceğim süre (B serisinde piksel
karşılaştırma betiği yok, doğrulama görsel — senin pencereyi açıp bakman gerekir; geri-dönüş
turları bu sayının üstüne eklenir, takvimde muhtemelen 1,5-2 kat).

Avare işler (AV-1/2/3): bitti, ayrıntı `docs/avare.md`.

2026-11-17: diyaloglar (sayı, Settings, Print, Save sayfası) sıkı Qt ölçüsüne indi, ayrıntı `docs/kompakt-olcu.md`.

## Açık kalemler

- **Canon MF4010 renkli yoğun sayfada yarıda kalıyor** (error 31; 600 dpi %2-18, 300 dpi bazen geçiyor bazen %30-70). Tarayıcı her blok isteğine
  ~15 ms'de cevap veriyor (~3,4 MB/s); tampon taşıyor. Bizim tarafta gecikme yok (`SCANPLUS_TRACE=1`
  ile `list_usb --scan --dpi 600`). Çözüm için Canon'un kendi sürücüsünün parametreleri gerekebilir.
  Kopmadan sonra tam toparlama yapılıyor; cihaz sessiz kalırsa durum çubuğunda "⚠ Reset scanner", Refresh de önce toparlıyor (2026-12-13).

- **C1 (iced) kısıtlamaları:** uzun kart adı iki satıra bölünmez, kesilir; 125 % / 150 % ölçek yalnızca
  penceresiz çizimle denendi; gerçek Canon taraması ve gerçek basma yeni arayüzle denenmedi.
- **B2 kısıtlamaları:** 4000 px üstü taramada "Actual Size" doğru boyutta ama büyütülmüş
  küçük kopyayı gösterir (dosya tam). Ctrl basılıyken imleç açık el olmuyor.
- **B3 kısıtlamaları:** Add Pictures BMP açamaz (`image` crate'inde bmp özelliği kapalı);
  Windows ileti kutusu özel düğme adı göstermediği için kapanış sorusu Yes/No/Cancel ile
  sorulur (metin ne yaptıklarını söyler).
- **WIA tarayıcı arka ucu yazılmadı** (Python: `core/wia.py`). Canon USB yazıldı: oturum
  `scanplus-canon` (`Port` trait, sahte portla testli), Windows borusu `scanplus-device/usbscan.rs`,
  MF4010 bulunuyor ve tarıyor. Komut sırası Python'la gözle karşılaştırıldı; sıra için otomatik
  karşılaştırma betiği yok (paket baytları `karsilastir_canon.py` ile FARK YOK).
- **B4 kısıtlamaları:** cetveller Qt yerine kendi küçük çizicimizle yakılıyor (aynı yer,
  boyut ve renk; cm rakamları yedi parçalı, bayt Python'unkiyle aynı değil).
- **B5 kısıtlamaları:** kart menüsünün Save...'ı ScanIt'teki gibi ayrı pencerede değil, ortadaki
  Save sayfasında açılır; dosya listesinin "The files written to the folder" ipucu yok.
- **B6 kısıtlamaları:** elle yüzde ScanIt'teki gibi listeye değil, "Custom percentage" satırının
  altındaki kutuya yazılır; basma sayfa sayfa (ilerleme penceresi; Cancel ya da Esc durdurur),
  gerçek yazıcıya basarak denenmedi (Microsoft Print to PDF kaydetme
  penceresi açtığı için otomatik denenemiyor).
- **Bilevel TIFF Group 4 değil.** `tiff` crate'inin yazıcısında G4 kodlayıcı yok;
  siyah-beyaz TIFF 8-bit gri (0/255) olarak yazılıyor, piksel doğru ama sıkıştırma
  yöntemi Pillow'unkiyle aynı değil.
- **Gauss bulanıklaştırma / keskinleştirme / ince döndürme (bicubic) / LANCZOS
  yeniden ölçekleme** gerçek evrişimle yazıldı, Pillow'un kutu-bulanıklaştırma
  yaklaşımıyla bit-bir aynı değil (piksel yakın, bayt farklı).
- **B7'den kalan:** Python ScanIt ile yan yana görsel karşılaştırma turu yapılmadı (ScanIt'i
  çalıştırmak onun kayıt defteri ayarlarına yazar; tur kullanıcıya kaldı).
- ScanIt'in kayıt defteri ayarları ilk açılışta `reg query /s` ile devralınıyor (ana, `adjust\`,
  `print\`; REG_DWORD sayıları dahil). Print ayarlarının değerleri ScanIt'te hiç yazılmadıysa yok.

## Bilinen sapmalar

- **ScanIt'te olmayanlar (kullanıcı isteği, 2026-12-23):** yazı 12 yerine 14 px; Print penceresinde Subset (tek/çift; ayar adı
  `print/subset`), önizleme büyütme ve ilerleme penceresi PDF Touch+'tan. Karşılaştırma dökümleri Subset'i dışarıda bırakır.

  Parça parça okumada 300 dpi daha erken kopuyordu; sorunu çözmüyor, yalnızca azaltıyor. 2026-12-13.

## Maliyet

| Tarih | Not |
|---|---|
| 2026-10-25 | A0: boş pencere, 12.6 MB. A2/A3/A4(demo) sonrası release 13.1 MB. |
| 2026-10-26 | B1 sonrası dağıtım klasörü 16.2 MB (ikonlar gömüldü). B7 sonrası 19.9 MB. |
| 2026-12-23 | iced'e geçiş (C1) sonrası dağıtım klasörü 14.4 MB. |
