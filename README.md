# FUMTECH Browser

Browser ringan untuk Windows, ditulis dengan **Rust** + **wry/tao**, memakai engine **WebView2** (bawaan Windows). Fokus: kecil, hemat memori, tanpa membawa engine sendiri.

![status](https://img.shields.io/badge/platform-Windows-blue) ![rust](https://img.shields.io/badge/rust-2021-orange)

## Kenapa ini bagus dipakai

- **Ukuran kecil.** `.exe` cuma ~770 KB karena tidak membundel Chromium. Engine dipakai dari WebView2 yang sudah ada di Windows.
- **Hemat memori.** Tab tersembunyi di-*suspend* (`TrySuspend`) dan diturunkan ke `MemoryUsageLevel::Low`, jadi renderer tidak menyimpan halaman/JS aktif.
- **Native Windows.** Render mulus dengan DPI per-monitor, tampilan mengikuti tema gelap.
- **Test blocking iklan.** Blokir domain iklan/tracker via `WebResourceRequested` (daftar di `assets/blocklist.txt`).
- **Fitur dasar lengkap.** Multi-tab, riwayat, bookmark, unduhan, saran dari riwayat saat mengetik di address bar maupun kolom "Cari di web" di tab baru.
- **Halaman internal ringan.** `fumtech://newtab`, `fumtech://history`, `fumtech://bookmarks`, `fumtech://downloads`.
- **Installer otomatis.** Saat instalasi, WebView2 Runtime dipasang otomatis kalau belum ada (cek registry dulu, tidak install ulang).

## Kekurangan / catatan

- **Butuh WebView2 Runtime.** Di Windows 11 sudah bawaan; Windows 10 perlu dipasang (installer menanganinya otomatis, tapi butuh koneksi internet saat instalasi).
- **Belum ada ekstensi.** Tidak mendukung Chrome Web Store.
- **Blokir iklan dasar.** Berbasis daftar domain sederhana, bukan filter penuh seperti uBlock Origin.
- **Belum ada sinkronisasi.** Riwayat/bookmark disimpan lokal saja (JSON di `%APPDATA%`).
- **Fitur masih minimal.** Belum ada profil, manajer sandi, tab grup, pembaca PDF khusus, dsb.
- **Mode hemat.** Tab tidak aktif di-*suspend* (`TrySuspend`) dan diturunkan ke `MemoryUsageLevel::Low`, sementara tab aktif tetap penuh (tanpa batas heap/GPU/proses) agar halaman berat tidak blank atau crash.
- **Eksperimental.** Proyek awal (v0.2.0), gunakan untuk pemakaian ringan.

## Cara install

### 1. Pakai installer (disarankan)

1. Unduh `FUMTECH-Browser-Setup.exe` dari rilis (atau build sendiri, lihat bagian bawah).
2. Jalankan installer. WebView2 Runtime dipasang otomatis bila belum ada.
3. Shortcut akan dibuat di **Desktop** dan **Start Menu**.

### 2. Pakai file `.exe` langsung

1. Unduh `dist/fumtech-browser.exe`.
2. Pastikan **WebView2 Runtime** sudah terpasang (bawaan Windows 11; Windows 10 unduh dari [Microsoft](https://go.microsoft.com/fwlink/p/?LinkId=2124703)).
3. Klik dua kali `.exe`.

## Build dari source

Butuh [Rust](https://rustup.rs/) (stable).

```bash
git clone https://github.com/fallwxyz/browser.git
cd browser
cargo build --release
```

Hasilnya di `target/release/fumtech-browser.exe`.

### Membuat installer

Butuh [Inno Setup](https://jrsoftware.org/isinfo.php) dan `MicrosoftEdgeWebview2Setup.exe` (letakkan di folder `installer/`).

```bash
iscc installer/fumtech-browser-setup.iss
```

Hasil installer di `installer/output/FUMTECH-Browser-Setup.exe`.

## Struktur proyek

```
src/
  main.rs     # entry point, window, tab, event loop, IPC chrome<->Rust
  store.rs    # riwayat & bookmark (JSON di %APPDATA%)
  internal.rs # halaman fumtech:// (newtab, history, bookmarks, downloads)
  adblock.rs  # blokir domain via WebResourceRequested
assets/
  chrome.html   # UI tab bar + toolbar (WebView)
  blocklist.txt # daftar domain iklan
  icon.ico/png  # ikon aplikasi
  app.rc        # resource Windows (ikon + manifest)
installer/
  fumtech-browser-setup.iss # skrip Inno Setup
dist/
  fumtech-browser.exe       # build release terbaru (untuk dibagikan)
```

## Kontribusi

Kontribusi terbuka. Silakan fork, buat branch, lalu kirim pull request. Untuk perubahan besar, buka issue dulu agar bisa didiskusikan.

## Lisensi

Belum ditentukan. Hubungi pemilik repo sebelum mendistribusikan ulang.
