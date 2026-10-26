# Scan+ — durum

Kurallar: `AGENTS.md`. Mimari: `docs/PLAN.md`. Son güncelleme: 2026-10-26.

**Sıradaki iş:** Açık kalemler yukarıdan aşağı: araç ipucu balonu, ScanIt'in `adjust\`/`print\`
kayıt defteri ayarlarının devralınması, B3/B4/B5/B6 kısıtlamaları; USB/WIA gerçek donanım
gerektirir, B8 isteğe bağlı.

## Aşamalar

| | Aşama | Commit | Tahmini sürem |
|---|---|---|---:|
| ✅ | A0 iskelet | `176d9c4` | |
| ✅ | A1 çekirdek modeller | `959579a` | |
| ✅ | A2 görüntü işleme (`scanplus-raster`), `karsilastir_raster.py` FARK YOK | `c70ec00` | |
| ✅ | A3 dosya yazma/okuma (`scanplus-io`), `karsilastir_io.py` FARK YOK | `27b5ffa` | |
| 🔄 | A4 tarayıcılar (`scanplus-device`) | demo bitti (`karsilastir_demo.py` FARK YOK); USB/WIA yok | `440867f` | |
| ✅ | B1 ana pencere kabuğu (üç sütun, menüler, araç çubuğu, ayar deposu) | `a7b672e` |
| ✅ | B2 önizleme ve tarama (prescan/scan iş parçacığında, dpi menüsü, mm kırpma kutusu, Find Originals) | `d2959b7` |
| ✅ | B3 gruplar ve kartlar (anne/çocuk kart, + ile kesme/yeniden tarama, grup filtresi, sürükleyerek sıralama, kart menüsü, Undo/Redo, Close) | `73277d8` |
| ✅ | B4 cetveller ve hassas döndürme (Measure, kalibrasyon, Resize Picture to Ruler, Straighten açı menüsü, cetvellerin dosyaya yakılması) | `4d357f4` |
| ✅ | B5 Save sayfası (sekmeler, klasör, dosya adları, Save As), kart menüsünden tek kart kaydetme, Settings, About | `e19903b` |
| ✅ | B6 yazdırma (Print penceresi, sayfa önizlemesi, sürücü özellikleri, GDI ile basma; Microsoft Print to PDF ile denendi) | `1241827` |
| ✅ | B7 cila: klavye kısayolları (menülerde de yazılı), Esc ile katman kapatma, Color/Mode ayarlarının saklanması | `463a0ae` |
| ✅ | B2+ kırpma kutusu tutamaçları/taşıma/gölge, Hold ile kaydırma, cetvel cm rakamları ve kaydırma hizası, zoom yüzdesi | `8b9d830` |
| ✅ | B2+ pencere ekranın çalışma alanına sığar, konumu/boyutu `settings.txt`'de saklanır | `ff0f546` |
| ⏸ | B8 denetçi (isteğe bağlı) | 1 sa |
| | **B1-B7 toplam** | | **~9–13 sa** |

"Tahmini sürem": benim yazıp `--demo` ile kendi kendime deneyeceğim süre (B serisinde piksel
karşılaştırma betiği yok, doğrulama görsel — senin pencereyi açıp bakman gerekir; geri-dönüş
turları bu sayının üstüne eklenir, takvimde muhtemelen 1,5-2 kat).

Avare işler (AV-1/2/3): bitti, ayrıntı `docs/avare.md`.

## Açık kalemler

- **B2 kısıtlamaları:** 4000 px üstü taramada "Actual Size" doğru boyutta ama büyütülmüş
  küçük kopyayı gösterir (dosya tam); fare tekerleğiyle yakınlaştırma, Ctrl/orta tuşla
  kaydırma, çift tıkla sığdırma ve kırpma kutusunun ortasındaki + yok; kırpma kutusu ok
  tuşlarıyla oynatılmıyor; kenarında "karınca yürüyüşü" kesik çizgi yok (düz siyah-beyaz).
- **B3 kısıtlamaları:** önizleme gösterilirken Rotate/Flip yalnızca yeni taramaları çevirir,
  önizlemenin kendisi dönmüş çizilmez (ScanIt çeviriyor; kırpma kutusunun dönmüş eşlemesi
  yazılmadı); Add Pictures dosyanın kendi dpi'sini okumaz (300 sayılır); sürüklenen kart
  listenin kenarında listeyi kaydırmaz;
  Windows ileti kutusu özel düğme adı göstermediği için kapanış sorusu Yes/No/Cancel ile
  sorulur (metin ne yaptıklarını söyler).
- **USB/WIA tarayıcı arka ucu yazılmadı.** `scanplus-canon`'un saf protokolü hazır
  (AV-3) ama `windows-sys`/`windows` ile gerçek I/O (SetupAPI, overlapped okuma/yazma,
  WIA COM) henüz yok: gerçek donanımla sınanamadan yazmak riskli bulundu. Python
  karşılığı: `core/usbscan.py`, `core/wia.py`.
- **B4 kısıtlamaları:** cetveller Qt yerine kendi küçük çizicimizle yakılıyor (aynı yer,
  boyut ve renk; cm rakamları yedi parçalı, bayt Python'unkiyle aynı değil); düzleştirme
  menüsünde bir açının üstüne gelince dönmüş resim önceden gösterilmiyor; seçili cetvelin
  uzunluğu cetvelin üstünde değil durum çubuğunda yazıyor; Shift ile yataylama yalnızca
  basılırken tutulan Shift'e bakıyor.
- **B5 kısıtlamaları:** kart menüsünün Save...'ı ScanIt'teki gibi ayrı pencerede değil, ortadaki
  Save sayfasında açılır; dosya adı listesi kaydırılmaz, 6 addan sonrası "... and N more" olur.
- **B6 kısıtlamaları:** Print penceresinde yazıcının durumu/türü satırları yok; ölçek listesine
  elle yüzde yazılamıyor (yalnızca listedekiler); önizlemede tarama sürüklenerek
  konumlanmıyor (X/Y kutuları çalışıyor); basma arayüz iş parçacığında, ilerleme
  penceresi ve iptal yok.
- **Bilevel TIFF Group 4 değil.** `tiff` crate'inin yazıcısında G4 kodlayıcı yok;
  siyah-beyaz TIFF 8-bit gri (0/255) olarak yazılıyor, piksel doğru ama sıkıştırma
  yöntemi Pillow'unkiyle aynı değil.
- **Gauss bulanıklaştırma / keskinleştirme / ince döndürme (bicubic) / LANCZOS
  yeniden ölçekleme** gerçek evrişimle yazıldı, Pillow'un kutu-bulanıklaştırma
  yaklaşımıyla bit-bir aynı değil (piksel yakın, bayt farklı).
- Slint lisansı (GPLv3 / royalty-free) kararı bekliyor.
- **B7'den kalan:** Python ScanIt ile yan yana görsel karşılaştırma turu yapılmadı (ScanIt'i
  çalıştırmak onun kayıt defteri ayarlarına yazar; tur kullanıcıya kaldı).
- **ScanIt'in kayıt defteri ayarları kısmen devralınıyor (B1).** Ana pencere ayarları
  (`Setting`: cihaz, kaynak, mod, klasör, çözünürlükler, ...) `reg query` ile ilk açılışta
  okunuyor (`scanplus-app/src/store.rs`); `AdjustSetting`/`PrintSetting` ScanIt'in kayıt
  defterinde alt anahtarlarda (`adjust\`, `print\`) olduğu için henüz devralınmıyor,
  ilgili aşamada (B2/B6) eklenecek.
- **Araç ipucu balonu yok.** Durum çubuğunda veya fareyle bekleyince çıkan ScanIt
  tipi ipucu kutusu B1'de yazılmadı; tooltip metinleri `Action::hover_tip` içinde
  hazır, yalnızca `accessible-label` olarak okunabiliyor (ekran okuyucu için yeterli).

## Maliyet

| Tarih | Not |
|---|---|
| 2026-10-25 | A0: boş pencere, 12.6 MB. A2/A3/A4(demo) sonrası release 13.1 MB. |
| 2026-10-26 | B1 sonrası dağıtım klasörü 16.2 MB (ikonlar gömüldü). B7 sonrası 19.9 MB. |
