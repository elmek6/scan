# Kalan işler (sonraki agent için)

Yazıldı: 2026-10-26. Kurallar `AGENTS.md`, durum `ASAMALAR.md`, PDF Touch+'tan alınacaklar
`docs/pdftouch-notlari.md`. Kullanıcının çalışma isteği: **işleri tek tek deneme; hepsini yaz,
sonra görsel + işlev testini toplu yap** (ekran görüntüsü gerekiyorsa planla, hepsini bir turda al).
Her parça bitince `Derle.bat` + yerel commit. Derle.bat sonunda programı açar: **pencereyi kapat.**

Ağırlıklar kabaca (toplam 100). Biten: 1-6 ve 8; 0. maddenin büyük kısmı (2026-10-27).
7 de kod olarak bitti; kalan: 0'ın küçük kalemleri, gerçek yazıcıyla basma denemesi.

## Sıradaki yönetici ajan için (2026-12-23)

Dal `iced`: arayüz iced 0.14 üstünde, `Derle.bat` temiz. Kod haritası `AGENTS.md > Katmanlar`.

1. **Kullanıcı onayıyla `iced` dalını `main`'e al** (push yalnızca istenirse).
2. **Gerçek Canon MF4010 ile bir tarama**: ilerleme, Abort, "⚠ Reset scanner" yeni arayüzde denenmedi.
   Gerçek tarama görüntüsünün ekran görüntüsü alınmaz; sonucu kullanıcı söyler.
3. **Gerçek yazıcıya basma** (kullanıcıyla): ilerleme durum çubuğunda, Esc durdurur.
4. **125 % / 150 % ekran ölçeği**: çizgiler net mi, menüler yerinde mi, pencere sığıyor mu.
5. Pencerede henüz denenmeyenler: Add Pictures, kapanış sorusu (kaydedilmemiş tarama), pencere
   yerinin saklanması, açılır listeler, kaydırıcılar, Custom angle kutusu, Settings.
6. Zoom'lu resimde kaydırma çubuğunu fareyle tutma (`paneview.rs` `scroll_marks` şimdi yalnızca çizer).
7. ScanIt ile yan yana görsel tur (kullanıcı).

Çalışma biçimi: sayfalar ayrı dosyalarda olduğu için paralel agent'lara bölünür (`sideview`,
`cardview`, `paneview`, `saveview`, `printview`, `popups`); `window.rs`, `widgets.rs`, `look.rs`,
`desk.rs`, `events.rs`, `app.rs` yönetici ajanındır. Agent'lara `rm`, `git commit`, `mv` yaptırma:
bunlar her seferinde kullanıcıya izin sorar; kendi `target` klasörlerini açtırma, silmeleri gerekir.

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

WIA arka ucu (Canon USB yazıldı), TIFF G4, Pillow ile bit-bir bulanıklaştırma,
ScanIt ile yan yana görsel tur (kullanıcı). Ayrıntı `ASAMALAR.md > Açık kalemler`.
