# Canon MF4010: renkli yoğun sayfada tarama yarıda kalıyor (error 31)

Durum: 2026-12-13, commit `741cce3`. Açık kalem (`ASAMALAR.md`).

## 2026-12-13 akşam: ölçümler geçersiz

Yukarıdaki ölçümlerin hepsi tarayıcı **Etron USB 3.0 ek denetleyicisine** (PCI 1B6F:7023) takılıyken
yapıldı; o sırada VueScan de %10'da takıldı. Kablo Intel'in USB 2.0 girişine alındı. Python ScanIt
orada 300 dpi'yi duraklaya duraklaya bitirdi, Scan+ yine koptu. Blok okuma Python'la birebir aynı
hale (0x1000'lik parçalar) geri alındı; ölçümler Intel girişinde yeniden yapılacak.

## Belirti

- Renkli, yoğun sayfada tarama ortada kopuyor: `ReadFile` → Win32 error 31. Beyaz sayfada sorun yok.
- 600 dpi: her denemede %2-18 arası. 300 dpi: bir kez sonuna kadar geçti, bir kez %29'da koptu.
- Kopmadan sonra cihaz cevap vermiyor. Yazılımla toparlanıyor (`list_usb --recover`: boru iptali,
  boru sıfırlama, boşaltma, abort). Tarama da hata olunca bunu kendisi yapıyor.

## Ölçümler (gerçek cihaz, `SCANPLUS_TRACE=1 list_usb --scan --dpi N`)

| Deneme | Sonuç |
|---|---|
| 300 dpi, 4 KB'lık okumalar (Python/SANE gibi) | blok başına ~37 ms, 19,8 MB'ta (%73) koptu |
| 300 dpi, her bloktan sonra 20 ms bekleme | 0,37 MB'ta (2 sn) koptu |
| 300 dpi, blok tek okumada (61 440 B) | bir kez tam geçti (2560×3508, 23 sn), bir kez 7,9 MB'ta koptu |
| 600 dpi, blok tek okumada | 2-19 MB arası koptu |
| 600 dpi, canlı resim kapalı | 15 MB'ta koptu (başka denemede 2 MB) |
| 600 dpi, zamanlayıcı 1 ms (`timeBeginPeriod`) | değişmedi, 19 MB'ta koptu |

Blok başına süreler (600 dpi):
- İsteği yazmak 0 ms.
- Tarayıcının cevap başlığı (header) **~15 ms**, sabit.
- Veriyi okumak 2-3 ms.

Kopmadan önce bizim tarafta bir duraklama yok. Bir denemede tarayıcının kendisinden gelen 159 ms'lik
bir boşluk görüldü; ardından bloklar 4 ms'de bir geldi.

## Yorum

- **Protokol doğru.** Başarılı taramada resim geldi (ortalama gri değeri 115). İlk "beyaz resim"
  denemesinde cam büyük ihtimalle boştu.
- **Tarayıcının tamponu küçük.** Okumayı yavaşlatmak her seferinde daha erken kopmaya yol açtı.
- **Tempoyu tarayıcı belirliyor.** Her blok isteğine ~15 ms'de cevap veriyor; 61 KB'lık blokla bu en
  çok ~3,4 MB/s eder. 600 dpi renkte tarama kafası muhtemelen bundan hızlı veri üretiyor ve tampon
  taşıyor. Yoğun sayfanın daha çabuk taşıması, tarayıcının veriyi içeride sıkıştırdığını
  düşündürüyor (doğrulanmadı).
- Bilgisayar tarafında yapılabilecek hızlandırma kalmadı.

## Web araştırması (ajan; SANE kodunu satır satır okumadı, yapay zekâ özetinden aktardı)

- SANE `pixma_imageclass.c`:
  - Veriyi en çok 4 KB parçalarla, sırayla okuyor.
  - Boş blokta 100 ms bekliyor.
  - MF4010'a özel bir dal yok.
  - Boruyu kurtarmıyor; `pixma_reset_device` ENOTSUP döndürüyor.
- Microsoft, boru hatasından kurtulmak için önce `IOCTL_RESET_PIPE` öneriyor (bizim yaptığımız).
- Bulunamayanlar: usbscan için okuma boyutu kuralı, aynı anda birden fazla okuma bekletme (pipelining)
  belgesi, bu takılmaya dair bir hata kaydı.
- Kaynaklar:
  - gitlab.com/sane-project/backends (`backend/pixma/pixma_imageclass.c`, `pixma_io_sanei.c`)
  - learn.microsoft.com (`how-to-recover-from-usb-pipe-errors`, `ni-usbscan-ioctl_reset_pipe`)

## Kodda şimdiki hali

- `scanplus-canon`:
  - `block_read_chunk`: blok tek okumada alınıyor (Python'dan sapma; `ASAMALAR.md > Bilinen sapmalar`).
  - `Session::recover` ve `drain`: kopmadan sonra toparlama.
  - `Session::trace`: son 40 blok.
  - `expected_len`: tampon baştan ayrılıyor.
- `scanplus-device`:
  - `usbscan::reset_pipes`: boru iptali ve sıfırlama.
  - `HighPriority`: okuma süresince iş parçacığının önceliği yüksek.
  - `canon::recover_all`.
  - Cevap vermeyen cihazda borular sıfırlanıp tarama bir kez daha deneniyor.
  - `LivePicture`: canlı resim parça parça çevriliyor.
- `scanplus-app/render.rs`: canlı önizleme önce küçültülüp sonra beyazla tamamlanıyor (büyük taramada
  şerit ve kırpma çerçevesi zıplamasın diye). Gerçek ekranda henüz görülmedi.

## Sonraki adım seçenekleri

1. **Canon'un kendi sürücüsünü dinlemek (önerilen).** Canon WIA sürücüsüyle 600 dpi renk taranırken
   USB trafiği USBPcap ile kaydedilir. Bakılacaklar: scan_param'daki farklar (motor hızı?), blok
   boyutu, istek düzeni. Kurulumu ve kaydı kullanıcı yapar; kayıtta tarama görüntüsü olacağı için
   yalnızca komut paketleri okunur.
2. **Etrafından dolaşmak.** Kopunca gelen kısmı saklamak, ya da yüksek dpi'de taramayı birkaç şeritte
   (alan alan) yapıp birleştirmek.
3. **UI'a "Reset scanner" komutu** (`recover_all`), otomatik toparlama yetmediği durumlar için.
