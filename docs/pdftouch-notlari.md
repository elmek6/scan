# PDF Touch+'tan alınabilecekler

Kardeş proje `..\PDF Touch+` (yalnızca okunur) aynı usulle, Slint 1.18 ile yazıldı. Scan+'ta
karşılığı eksik ya da zayıf olan yerlerde **önce oraya bak**, parçayı uyarlayarak kopyala.
Yollar `..\PDF Touch+\crates\pdftouch-app\` altındadır. (2026-10-26)

## Zaten alındı

- **İpucu balonu**: `ui/main.slint` içindeki `global Tip` + `component HoverTip` + pencerenin
  sonunda `Tip.fresh` zamanlayıcısı. Scan+'ta `ToolButton`, `CardButton`, `Card`, zoom düğmesi,
  kırpma kutusunun + düğmesinde var. Yeni düğme eklerken `HoverTip { hovered: touch.has-hover; text: ...; }`.
- **Tekerlek olayı**: `TouchArea.scroll-event(event)` → `event.delta-y`. **Dikkat:** PDF Touch+
  bir tekerlek tıkını 120 px sanıyor; Slint'in winit arka ucu (`i-slint-backend-winit-1.18.1/
  winitwindowadapter.rs:1472`) `LineDelta * 60` veriyor, yani bir tık = **60 px**. Scan+ 60 kullanır.

## Alınacaklar (kalan işlerde işe yarar)

| Scan+'ta ihtiyaç | PDF Touch+'ta nerede | Not |
|---|---|---|
| Yazdırma ilerleme penceresi ve iptal (B6) | `printjob.rs` `PrintRun::step` / `cancel` (s. ~520-553), `controller.rs` `step_print` / `cancel_print` (s. ~1165-1200), `slintapp.rs` 15 ms'lik `slint::Timer` "ticker" (s. ~244-262), `printform.rs` `progress(done, total)` | Her tikte **bir sayfa** basılır, arada pencere cevap verir; iptal `job.abort()`. Scan+'ta basma şu an arayüz iş parçacığında tek seferde. |
| Print'te elle yüzde yazma (B6) | `printjob.rs:264` `parse_percent` (`%`, virgül, boşluk toleranslı), `printform.rs` "Custom percentage" satırı (s. 25-61) | ScanIt'te combobox düzenlenebilir: "137" yaz + Enter/Tab. |
| Print önizlemesinde taramayı sürükleme (B6) | `gesture.rs` (taşıma/boyut durum makinesi, pencere bilmez), `view.rs` (ekran ↔ sayfa mm dönüşümü, tutamaç vurma) | Scan+'ta `gesture.rs` cetveller için var; aynı desen. |
| Yazıcı durumu/türü satırları (B6) | `winprint.rs` (yazıcı listesi, sürücü penceresi) | `GetPrinterW` seviye 2: `Status`, `pDriverName`, `pComment`, `pLocation`. |
| Kayan listelerde "şu öğeyi görünür yap" | `thumbs.rs` (hücre ↔ kaydırma), `panelstate.rs` | Kart listesi için `ensureWidgetVisible` karşılığı gerekirse. |
| Uzun içerikte görünür aralık hesabı | `strip.rs` (`visible`, `keep`, zoom'da yerini koruma `place`) | Scan+'ta tek resim olduğu için şart değil; çok sayfalı Print önizlemesinde işe yarar. |
| Soru pencereleri tek tip form | `dialogform.rs` | Scan+ `ask()` ile Windows ileti kutusu kullanıyor; "Custom angle..." / "Turn by..." gibi sayı soran pencereler için bu form yapısı uygun. |
| Dar ekranda pencere / çalışma alanı | `appicon.rs` | Scan+'ta `placement.rs` zaten var; karşılaştırma için. |

## Ortak dersler

- Slint `ScrollView`'da `viewport-y/height` **eskidi**: `content-y`, `content-height` kullan.
- `let` yerel değişkenler ve `PointerEvent` parametreli `function`'lar 1.18'de çalışıyor.
- Kenarlarda kesik çizgi (karınca yürüyüşü) için Slint'te çizgi deseni yok: `AntsEdge`
  (Scan+ `main.slint`) küçük dikdörtgenlerle çiziyor.
- Bir `TouchArea` herhangi bir tuş basılınca fareyi yakalar; orta tuşla kaydırma bu yüzden
  en üstteki `TouchArea`'da da ele alınmalı (`viewport.pan-event`).
