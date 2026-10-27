# Kalan işler (sonraki agent için)

Yazıldı: 2026-10-26. Kurallar `AGENTS.md`, durum `ASAMALAR.md`, PDF Touch+'tan alınacaklar
`docs/pdftouch-notlari.md`. Kullanıcının çalışma isteği: **işleri tek tek deneme; hepsini yaz,
sonra görsel + işlev testini toplu yap** (ekran görüntüsü gerekiyorsa planla, hepsini bir turda al).
Her parça bitince `Derle.bat` + yerel commit. Derle.bat sonunda programı açar: **pencereyi kapat.**

Ağırlıklar kabaca (toplam 100). Biten: 1-6 ve 8; 0. maddenin büyük kısmı (2026-10-27).
7 de kod olarak bitti; kalan: 0'ın küçük kalemleri, gerçek yazıcıyla basma denemesi.

## 0. Toplu görsel + işlev testi — büyük kısmı yapıldı (2026-10-27)

Araç: `tools/pencere.ps1` (pencere görüntüsü + tıklama/sürükleme/tekerlek/tuş; koordinat =
görüntüdeki piksel). Önceki oturumda tıklamaların ulaşmaması, ön plana getirmek için basılan
**Alt tuşunun** pencerede menü kipini açıp tıklamayı yutmasıydı; artık Alt yalnızca pencere önde
değilse basılıyor. `--demo` ile pencerede denendi ve **doğru**: araç çubuğu ipucu balonu (ekran
içinde), tam tarama, kırpma kutusu köşe tutamaçları/gölge/karınca/ortadaki +, ok ve Shift+ok,
+ ile kesme, tekerlek zoom (tık ×1.25), çift tık sığdırma, zoom düğmesi 1:1 ve ok menüsü (durum
çubuğunun üstünde), dönmüş önizleme + kutuyu küçültme + kesme (kesilen yer kutunun gösterdiği,
90° dönmüş), kart sürükleyerek sıralama, Straighten açı menüsünde dönmüş önizleme (madde 5),
cetvel etiketi cetvelin üstünde.

Not: Python'un demo sayfası ham hâliyle "yüzü ters" (fotoğraf üstte, metin altta); "as scanned"
önizlemenin baş aşağı görünmesi doğru. Görünüm Python gibi 1600 px'lik küçük kopyayı gösterir
(%100'de basamaklı kenar Python'da da var).

Kalan (denenmedi):
- [ ] Save sayfasında 6'dan çok dosyalı liste: klasör kullanıcının gerçek resim klasörü
      (dosya adları kişisel) — denemek için Settings'te klasörü scratchpad'e çevir.
- [ ] Add Pictures dpi (Pillow ile üretilen 150 png / 600 jpg / 600 tif: Python 150, 600, 600 okur).
      `pencere.ps1` menüyü ve dosya penceresini süremiyor (menü ayrı yerel pencere; tıklama ana
      pencereye gidiyor): elle ya da kullanıcıyla denenmeli.
- [ ] Kart sürüklemede listenin kenarında kayma (liste kısa kaldı).
- [ ] Orta tuş / Ctrl+sol ile kaydırma, Hold aracı.

Bulgular (küçük, düzeltilmedi):
- Straighten çizgisi resmin dışına taşarsa taşan kısmı görünmüyor (çizgi resme yakılıyor;
  Python pencere koordinatında çiziyor).

## 5. B4: açı menüsünde önizleme + cetvel uzunluğu — bitti, pencerede denendi (2026-10-27)

## 7. B6: Print penceresi — kod bitti (2026-10-27)

Pencerede `--demo` ile denendi: Status/Type satırları, "Custom percentage" + yazılan yüzde,
Auto-Center kapalıyken önizlemede sürükleme (X/Y mm doğru). **Denenmedi:** gerçek basma ve
basarken ilerleme/Esc (Microsoft Print to PDF kaydetme penceresi açıyor) — kullanıcı bir yazıcıyla
denemeli. PDF Touch+'ın Print penceresi değişirse (orada üzerinde çalışılıyor) ayrı ilerleme
penceresi ve önizleme yenilikleri oradan alınabilir.

## 8. ScanIt kayıt defteri `adjust\` / `print\` devralma — bitti (2026-10-27)

## Kapsam dışı (kullanıcı ya da donanım)

USB/WIA gerçek arka uç (donanım gerekir), TIFF G4, Pillow ile bit-bir bulanıklaştırma,
Slint lisans kararı, ScanIt ile yan yana görsel tur (kullanıcı). Ayrıntı `ASAMALAR.md > Açık kalemler`.
