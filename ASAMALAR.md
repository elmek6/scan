# Scan+ — durum

Kurallar: `AGENTS.md`. Mimari: `docs/PLAN.md`. Son güncelleme: 2026-10-25.

## Aşamalar

| | Aşama | Durum | Commit |
|---|---|---|---|
| ✅ | A0 iskelet | bitti | `176d9c4` |
| ✅ | A1 çekirdek modeller | bitti | `959579a` |
| ✅ | A2 görüntü işleme (`scanplus-raster`) | bitti, `karsilastir_raster.py` FARK YOK | `c70ec00` |
| ✅ | A3 dosya yazma/okuma (`scanplus-io`) | bitti, `karsilastir_io.py` FARK YOK | `27b5ffa` |
| 🔄 | A4 tarayıcılar (`scanplus-device`) | demo bitti (`karsilastir_demo.py` FARK YOK); USB/WIA yok | `440867f` |
| ⏳ | B1 ana pencere | bekliyor | |
| ⏳ | B2 önizleme ve tarama | bekliyor | |
| ⏳ | B3 gruplar ve kartlar | bekliyor | |
| ⏳ | B4 cetveller | bekliyor | |
| ⏳ | B5 Save/Settings | bekliyor | |
| ⏳ | B6 yazdırma | bekliyor | |
| ⏳ | B7 paketleme | bekliyor | |
| ⏸ | B8 denetçi (isteğe bağlı) | bekliyor | |

Avare işler (AV-1/2/3): bitti, ayrıntı `docs/avare.md`.

## Açık kalemler

- **USB/WIA tarayıcı arka ucu yazılmadı.** `scanplus-canon`'un saf protokolü hazır
  (AV-3) ama `windows-sys`/`windows` ile gerçek I/O (SetupAPI, overlapped okuma/yazma,
  WIA COM) henüz yok: gerçek donanımla sınanamadan yazmak riskli bulundu. Python
  karşılığı: `core/usbscan.py`, `core/wia.py`.
- **Bilevel TIFF Group 4 değil.** `tiff` crate'inin yazıcısında G4 kodlayıcı yok;
  siyah-beyaz TIFF 8-bit gri (0/255) olarak yazılıyor, piksel doğru ama sıkıştırma
  yöntemi Pillow'unkiyle aynı değil.
- **Gauss bulanıklaştırma / keskinleştirme / ince döndürme (bicubic) / LANCZOS
  yeniden ölçekleme** gerçek evrişimle yazıldı, Pillow'un kutu-bulanıklaştırma
  yaklaşımıyla bit-bir aynı değil (piksel yakın, bayt farklı).
- Slint lisansı (GPLv3 / royalty-free) kararı bekliyor.
- ScanIt'in kayıt defteri ayarlarının (`HKCU\Software\ScanIt\ScanIt`) devralınıp
  devralınmayacağı kararı bekliyor.

## Maliyet

| Tarih | Not |
|---|---|
| 2026-10-25 | A0: boş pencere, 12.6 MB. A2/A3/A4(demo) sonrası release 13.1 MB. |
