# Kalan işler (sonraki agent için)

Yazıldı: 2026-10-26. Kurallar `AGENTS.md`, durum `ASAMALAR.md`, PDF Touch+'tan alınacaklar
`docs/pdftouch-notlari.md`. Kullanıcının çalışma isteği: **işleri tek tek deneme; hepsini yaz,
sonra görsel + işlev testini toplu yap** (ekran görüntüsü gerekiyorsa planla, hepsini bir turda al).
Her parça bitince `Derle.bat` + yerel commit. Derle.bat sonunda programı açar: **pencereyi kapat.**

Ağırlıklar kabaca (toplam 100). Biten: 1, 2, 3, 4, 6 kod olarak (~%60); **hiçbiri henüz
pencerede denenmedi** (aşağıdaki 0. madde).

## 0. Toplu görsel + işlev testi (ÖNCE BU) — %10

**2026-10-26 durumu:** Pencere deneme aracı (`winshot.ps1` türünden, PDF Touch+'takiyle aynı
yöntem: `SetProcessDPIAware` + `PrintWindow` + `SetCursorPos`/`mouse_event`/`SendKeys`,
scratchpad'e yazıldı, oturumla birlikte silindi — kalıcı değil) kuruldu ve pencere açılıp
`F5` (Prescan) ile demo taraması **çalıştığı doğrulandı** (ekran görüntüsü: kart, crop kutusu,
karınca yürüyüşü, + düğmesi doğru görünüyor). Ancak bu oturumda fare tıklamaları (toolbar
düğmeleri, kutunun ortasındaki +) pencereye ulaşmadı; yalnızca klavye kısayolları (F5, Esc)
güvenilir çalıştı. Kök neden muhtemelen test aracındaki koordinat karışıklığıydı: `PrintWindow`
pencerenin tamamını (başlık çubuğu dahil) çiziyor ama betik `ClientToScreen` ile istemci
koordinatı kullanıyordu — düzeltildi (artık ekran görüntüsündeki piksel ile tıklama koordinatı
birebir aynı, `GetWindowRect` kökenli). Düzeltmeden sonra pencere birkaç kez simge durumuna
küçüldü/bozuldu (otomasyonun `SetForegroundWindow`/Alt-tuş numarasıyla etkileşimi olabilir);
tekrar denenmedi — **süre sınırı yüzünden** bu oturumda tıklama tabanlı adımlar
(ipucu balonu, zoom, kırpma kutusu ok tuşları, döndürme/aynalama, kart sürükleme, Save sayfası)
denenemedi. Sıradaki agent: betiği `docs/pdftouch-notlari.md` tarzı bir yardımcı olarak yeniden
kurup (klasöre kalıcı yazmak istenirse kullanıcıya sor — kural gereği köke yeni dosya konmaz),
önce birkaç tıklamayla "ekran görüntüsü ↔ gerçek tıklama" eşleşmesini doğrulasın, sonra aşağıdaki
listeye geçsin.

Commit `de4bb2e` ve B5 liste commit'iyle gelenler, `--demo` ile:
- [ ] İpucu balonu: araç çubuğu düğmeleri (oklu düğmelerde ok kısmı da), kart düğmeleri, kart
      üstü (kart düğmesi üstündeyken kartın ipucuyla çakışıyor mu?), durum çubuğu zoom düğmesi.
      Balon ekran dışına taşmıyor mu (sağ kenar, durum çubuğu).
- [ ] Tekerlek zoom imlecin altındaki noktayı yerinde tutuyor mu; bir tık ×1.25 mi (tık = 60 px
      varsayıldı); "sığdır"da duruyor mu; 64× sınırı; küçük resimde 1:1'e kadar küçülme.
- [ ] Çift tık sığdırır; orta tuş ve Ctrl+sol sürükleme kaydırır (Select, Hold, Measure,
      Straighten araçlarında, önizlemede ve taramada). Ctrl+sol kırpma kutusunu oynatmamalı.
- [ ] Zoom düğmesi: tık 1:1, tekrar tık önceki zoom; ok menüsü Fit / 1:1 / 200 / 400 / 800.
      `Ctrl+0`, `Ctrl+Alt+0` (View menüsü) çalışıyor mu. Popup durum çubuğunun **üstünde** mi açılıyor.
- [ ] Kırpma kutusu: tıkladıktan sonra oklar 1 önizleme pikseli, Shift ×10, Ctrl sağ alt köşe;
      ok tuşları başka kısayolları bozmuyor; karınca yürüyüşü akıyor ve köşelerde kopuk değil.
- [ ] Kutunun ortasındaki +: yalnızca kutu ≥ 64 px iken; prescan grubunda dpi menüsü açar,
      tam taramada hemen keser; tarama sürerken soluk.
- [ ] Rotate/Flip (önizleme gösterilirken): önizleme dönmüş/aynalı çizilir, kutu doğru yerde,
      sürükleme/oklar dönmüş görüntüde doğru yöne gider; Crop alanındaki X/Y/W/H **yatak mm**
      kalır; sonra yapılan tarama kutunun gösterdiği yeri kesiyor mu (asıl doğruluk testi).
      Canlı tarama (Prescan sırasında) da dönmüş büyüyor mu.
- [ ] Add Pictures: 150/600 dpi PNG/JPEG/TIFF (Pillow ile **kodla üret**, scratchpad'e) → kartın
      boyutu/dpi'si doğru. Python karşılaştırması: aynı dosyalar için `round(Image.open(p).info.get('dpi',(300,300))[0]) or 300`.
- [ ] Kart sürükleme: liste uzunken kartı listenin alt/üst kenarına götür, liste kayıyor.
- [ ] Save sayfası: 6'dan çok dosyada liste 6 satır yüksekliğinde ve kaydırılabiliyor.
Bulunan hataları düzelt, `ASAMALAR.md`'deki ilgili satırları güncelle, commit.

## 5. B4: açı menüsünde önizleme + cetvel uzunluğu — %8

- [ ] Straighten çizgisinden sonra açılan menüde (`slintapp.rs` `angle_menu`, `rust-popup`,
      `MenuLines`) bir açının üstüne gelince dönmüş resim gösterilsin, menü kapanınca (seçilmeden)
      eski haline dönsün. Python: `main_window.py` `on_angle_line` / `_show_angled`.
      `MenuLines`'a `hovered(int)` geri çağrısı eklenmeli (`line-area.has-hover` değişince).
- [ ] Seçili cetvelin uzunluğu durum çubuğu yerine cetvelin üstünde yazsın (Python `preview.py`
      ScanPane cetvel çizimi).
- [ ] Shift ile yataylama: Python basılı tutma anına değil hareket anındaki Shift'e bakıyor mu, kontrol et.

## 7. B6: Print penceresi — %17

PDF Touch+ karşılıkları `docs/pdftouch-notlari.md` tablosunda.
- [ ] Ölçek kutusuna elle yüzde (ScanIt `print_dialog.py` s. ~335: "137" + Enter/Tab).
- [ ] Önizlemede taramayı fareyle sürükleyerek konumlama (X/Y kutuları zaten var).
- [ ] Yazıcının durum/tür/yer satırları (`GetPrinterW` seviye 2).
- [ ] Basma iş parçacığı dışında ya da sayfa sayfa zamanlayıcıyla; ilerleme penceresi ve iptal.

## 8. ScanIt kayıt defteri `adjust\` / `print\` devralma — %5

`scanplus-app/src/store.rs` ana ayarları `reg query` ile ilk açılışta okuyor; `AdjustSetting` ve
`PrintSetting` alt anahtarları (`adjust\`, `print\`) eklenmeli. ScanIt'i **çalıştırma** (kayıt
defterine yazar); yalnızca `reg query` ile oku.

## Kapsam dışı (kullanıcı ya da donanım)

USB/WIA gerçek arka uç (donanım gerekir), TIFF G4, Pillow ile bit-bir bulanıklaştırma,
Slint lisans kararı, ScanIt ile yan yana görsel tur (kullanıcı). Ayrıntı `ASAMALAR.md > Açık kalemler`.
