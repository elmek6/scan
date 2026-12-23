# PDF Touch+'tan alınabilecekler

Kardeş proje `..\PDF Touch+` (yalnızca okunur) aynı usulle yazıldı; ikisi de iced 0.14 kullanır. Scan+'ta
karşılığı eksik ya da zayıf olan yerlerde **önce oraya bak**, parçayı uyarlayarak kopyala.
Çizim `crates/pdftouch-iced/`, penceresiz mantık `crates/pdftouch-ui/` altındadır.
Tablodaki satır numaraları 2026-10-26'dan kalmadır, dosya adıyla ara.

## Alınacaklar (kalan işlerde işe yarar)

| Scan+'ta ihtiyaç | PDF Touch+'ta nerede | Not |
|---|---|---|
| Yazdırma ilerleme penceresi ve iptal (B6) | `printjob.rs` `PrintRun::step` / `cancel` (s. ~520-553), `controller.rs` `step_print` / `cancel_print` (s. ~1165-1200), `printform.rs` `progress(done, total)` | Her tikte **bir sayfa** basılır, arada pencere cevap verir; iptal `job.abort()`. Scan+'ta basma şu an arayüz iş parçacığında tek seferde. |
| Print'te elle yüzde yazma (B6) | `printjob.rs:264` `parse_percent` (`%`, virgül, boşluk toleranslı), `printform.rs` "Custom percentage" satırı (s. 25-61) | ScanIt'te combobox düzenlenebilir: "137" yaz + Enter/Tab. |
| Print önizlemesinde taramayı sürükleme (B6) | `gesture.rs` (taşıma/boyut durum makinesi, pencere bilmez), `view.rs` (ekran ↔ sayfa mm dönüşümü, tutamaç vurma) | Scan+'ta `gesture.rs` cetveller için var; aynı desen. |
| Yazıcı durumu/türü satırları (B6) | `winprint.rs` (yazıcı listesi, sürücü penceresi) | `GetPrinterW` seviye 2: `Status`, `pDriverName`, `pComment`, `pLocation`. |
| Kayan listelerde "şu öğeyi görünür yap" | `thumbs.rs` (hücre ↔ kaydırma), `panelstate.rs` | Kart listesi için `ensureWidgetVisible` karşılığı gerekirse. |
| Uzun içerikte görünür aralık hesabı | `strip.rs` (`visible`, `keep`, zoom'da yerini koruma `place`) | Scan+'ta tek resim olduğu için şart değil; çok sayfalı Print önizlemesinde işe yarar. |
| Soru pencereleri tek tip form | `dialogform.rs` | Scan+ `ask()` ile Windows ileti kutusu kullanıyor; "Custom angle..." / "Turn by..." gibi sayı soran pencereler için bu form yapısı uygun. |
| Dar ekranda pencere / çalışma alanı | `appicon.rs` | Scan+'ta `placement.rs` zaten var; karşılaştırma için. |

## Ortak dersler (iced 0.14)

- Aynı katmanda **resimler çizgilerin üstüne** çizilir: resmin üstüne çizilecek şey `stack` içinde
  ayrı bir `canvas` olmalı.
- Tek iş parçacığı dışından pencereye iş `later::post` ile, gecikmeli iş `later::after` ile gelir.
- Düğme durumunu ilk `RedrawRequested` olayından öğrenir: penceresiz çizimde bu olay verilmezse
  bütün düğmeler gri görünür (`headless.rs`).
- Menüler kendi katmanımızda çizilir (`popups.rs`); boyları önceden hesaplanır ki pencereye sığsın.
