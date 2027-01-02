"""Membuat aplikasi Android. Pemakaian: python android/buat.py [--uji] [--tanpa-daftar]
Hasil: dist/CanCut-<versi>.apk (HP arm64) dan dist/pembaruan-android.json (daftar versi bertanda tangan).
--uji: hanya target/hp/CanCut-uji.apk untuk emulator x86_64, tanpa daftar versi. --versi X memalsukan versi uji.
--tanpa-daftar: daftar versinya ditandatangani di tempat lain (GitHub Actions).
--berdampingan: aplikasi terpisah bernama "CanCut MCP", bisa dipasang bersama CanCut yang sudah ada tanpa menghapusnya."""
import hashlib, os, re, secrets, shutil, subprocess, sys, zipfile
from pathlib import Path
from alat import API, BANGUN, EXE, JAR, ROOT, TRIPLE, jdk, lingkungan

uji = "--uji" in sys.argv
berdampingan = "--berdampingan" in sys.argv
abi = "x86_64" if uji else "arm64-v8a"
versi = re.search(r'^version = "(.+?)"', (ROOT / "Cargo.toml").read_text(encoding="utf8"), re.M)[1]
if "--versi" in sys.argv:
    versi = sys.argv[sys.argv.index("--versi") + 1]
a, b, c = map(int, versi.split("."))
# Android hanya menerima nomor yang naik; ruangnya lega untuk nomor rilis dari GitHub.
kode = a * 1_000_000 + b * 10_000 + c
kerja = ROOT / "target/hp" / ("uji" if uji else "rilis")
kerja.mkdir(parents=True, exist_ok=True)
rahasia = ROOT / "rahasia"


def jalan(*cmd, **k):
    r = subprocess.run([str(x) for x in cmd], **k)
    if r.returncode:
        sys.exit(f"Gagal: {Path(str(cmd[0])).name}")
    return r


# ---------- Pustaka Rust ----------
rumah = Path.home()
kargo = os.environ.get("CARGO_HOME") or str(rumah / ".cargo")
sembunyi = [] if uji else [f"--remap-path-prefix={rumah}=~", f"--remap-path-prefix={kargo}=cargo", f"--remap-path-prefix={ROOT}=cancut"]
profil = [] if uji else ["--release"]
env = lingkungan(abi, sembunyi)
if not uji:
    # Lokasi folder pembuat juga dibuang dari pustaka C.
    k = TRIPLE[abi].replace("-", "_")
    env[f"CFLAGS_{k}"] += f" -ffile-prefix-map={rumah.as_posix()}=~".replace(" ", " ")
if not uji:
    jalan(sys.executable, ROOT / "alat/lisensi.py", stdout=subprocess.DEVNULL)
if "--tanpa-rust" not in sys.argv:
    jalan("cargo", "rustc", "--lib", "--crate-type", "cdylib", "-j", os.environ.get("CANCUT_J", "7"), "--target", TRIPLE[abi], "--target-dir", "target/hp", *profil, cwd=ROOT, env=env)
pustaka = ROOT / "target/hp" / TRIPLE[abi] / ("debug" if uji else "release") / "libcancut.so"
data = pustaka.read_bytes()
nama = rumah.name
for t in (f"\\Users\\{nama}", f"/Users/{nama}"):
    data = data.replace(t.encode(), (t[:-len(nama)] + "x" * len(nama)).encode())
rapi = kerja / "libcancut.so"
rapi.write_bytes(data)
if uji:
    from alat import NDK
    jalan(NDK / f"llvm-strip{EXE}", "--strip-debug", rapi)

# ---------- Java ----------
kelas = kerja / "kelas"
shutil.rmtree(kelas, ignore_errors=True)
kelas.mkdir()
jalan(jdk() / f"javac{EXE}", "-nowarn", "-Xlint:-options", "--release", "17", "-classpath", JAR, "-encoding", "utf8", "-d", kelas, *(ROOT / "android/java").rglob("*.java"))
jalan(jdk() / f"java{EXE}", "-cp", BANGUN / "lib/d8.jar", "com.android.tools.r8.D8", "--release", "--min-api", API, "--lib", JAR, "--output", kerja, *kelas.rglob("*.class"))

# ---------- Isi APK ----------
sumber, dasar = kerja / "res.zip", kerja / "dasar.apk"
jalan(BANGUN / f"aapt2{EXE}", "compile", "--dir", ROOT / "android/res", "-o", sumber)
manifes = ROOT / "android/AndroidManifest.xml"
if berdampingan:
    isi = manifes.read_text(encoding="utf8")
    manifes = kerja / "AndroidManifest.xml"
    manifes.write_text(isi.replace('android:label="CanCut"', 'android:label="CanCut MCP"'), encoding="utf8")
jalan(BANGUN / f"aapt2{EXE}", "link", "-I", JAR, "--manifest", manifes, *(["--rename-manifest-package", "id.cancut.app.mcp"] if berdampingan else []), "--min-sdk-version", API, "--target-sdk-version", 34,
      "--version-code", kode, "--version-name", versi, "-o", dasar, sumber)
with zipfile.ZipFile(dasar, "a", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    z.write(kerja / "classes.dex", "classes.dex")
    for m in ("modnet.onnx", "yunet.onnx", "wajah.onnx"):
        z.write(ROOT / "vendor/models" / m, f"assets/{m}")
    z.write(ROOT / "vendor/LISENSI-LENGKAP.txt", "assets/LISENSI-LENGKAP.txt")
    for f in [rapi, *sorted((ROOT / "vendor/android" / abi).glob("*.so"))]:
        z.write(f, f"lib/{abi}/{f.name}", compresslevel=1 if uji else 9)
rata = kerja / "rata.apk"
jalan(BANGUN / f"zipalign{EXE}", "-f", "-P", "16", "4", dasar, rata)

# ---------- Tanda tangan APK: harus selalu sama, kalau tidak HP menolak pembaruan ----------
toko, sandi = rahasia / "android.p12", rahasia / "android-sandi.txt"
if not toko.exists():
    if os.environ.get("CI"):
        sys.exit("Kunci APK tidak ada. Kunci baru tidak dibuat di sini: HP akan menolak pembaruannya.")
    sandi.write_text(secrets.token_urlsafe(32), encoding="ascii")
    jalan(jdk() / f"keytool{EXE}", "-genkeypair", "-keystore", toko, "-storetype", "PKCS12", "-storepass:file", sandi, "-alias", "cancut",
          "-keyalg", "RSA", "-keysize", "3072", "-validity", "18250", "-dname", "CN=CanCut")
apk = kerja / f"CanCut-uji-{versi}.apk" if uji else ROOT / "dist" / f"CanCut-{'MCP-' if berdampingan else ''}{versi}.apk"
apk.parent.mkdir(exist_ok=True)
jalan(jdk() / f"java{EXE}", "-jar", BANGUN / "lib/apksigner.jar", "sign", "--ks", toko, "--ks-pass", f"file:{sandi}", "--v4-signing-enabled", "false", "--out", apk, rata)
jalan(jdk() / f"java{EXE}", "-jar", BANGUN / "lib/apksigner.jar", "verify", "--min-sdk-version", API, apk)
tujuan = kerja if uji else ROOT / "dist"
if "--tanpa-daftar" not in sys.argv:
    jalan("cargo", "run", "-q", "--example", "rilis", "--", "tanda", rahasia / "kunci-rilis.txt", versi, apk, ROOT / "installer/catatan-rilis.txt", tujuan / "pembaruan-android.json", cwd=ROOT)
print(f"{apk.name}: {apk.stat().st_size / 1e6:.0f} MB, sha256 {hashlib.sha256(apk.read_bytes()).hexdigest()}")
