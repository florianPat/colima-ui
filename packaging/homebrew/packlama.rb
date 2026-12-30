# Draft for the cask in our own tap. Version and sha256 come from the published release (the checksum is in the
# summary of the release workflow).
cask "packlama" do
  version "0.5.0"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"

  url "https://github.com/florianPat/colima-ui/releases/download/v#{version}/Packlama_#{version}_aarch64.dmg"
  name "Packlama"
  desc "Desktop app for Colima with a faster VM stack included"
  homepage "https://github.com/florianPat/colima-ui"

  livecheck do
    url :url
    strategy :github_latest
  end

  auto_updates true
  depends_on arch: :arm64
  depends_on formula: "docker"
  depends_on formula: "docker-buildx"
  depends_on formula: "docker-compose"
  depends_on formula: "docker-credential-helper"
  # colima and limactl in the VM package are built for the macOS of the build machine.
  depends_on macos: ">= :golden_gate"

  app "Packlama.app"

  uninstall quit: "io.github.florianpat.packlama"

  # The VM and its data in ~/.krun-lab are not the app's settings and stay.
  zap trash: [
    "~/.colima-ui",
    "~/.gap/run/colima-ui.sock",
    "~/Library/Caches/io.github.florianpat.packlama",
    "~/Library/Preferences/io.github.florianpat.packlama.plist",
    "~/Library/Saved Application State/io.github.florianpat.packlama.savedState",
    "~/Library/WebKit/io.github.florianpat.packlama",
  ]

  caveats <<~EOS
    The app is not notarized by Apple. If macOS blocks the first start, allow it in
    System Settings > Privacy & Security > Open Anyway.

    Without administrator rights, install with --appdir=~/Applications. From there Packlama
    also updates itself without a password.

    Uninstalling this cask removes only the app. The VM, its containers and volumes stay
    in ~/.krun-lab. To remove them as well, run:
      ~/.krun-lab/uninstall.sh
  EOS
end
