class Setwall < Formula
  desc "Fast, borderless, GPU-accelerated wallpaper picker for macOS and Linux"
  homepage "https://github.com/dwskme/setwall"
  version "0.3.0"
  license "MIT"

  on_macos do
    on_arm do
      url "https://github.com/dwskme/setwall/releases/download/v#{version}/setwall-macos-arm64.tar.gz"
      sha256 "REPLACE_WITH_MACOS_ARM64_SHA256"
    end
    on_intel do
      url "https://github.com/dwskme/setwall/releases/download/v#{version}/setwall-macos-x86_64.tar.gz"
      sha256 "REPLACE_WITH_MACOS_X86_64_SHA256"
    end
  end

  on_linux do
    url "https://github.com/dwskme/setwall/releases/download/v#{version}/setwall-linux-x86_64.tar.gz"
    sha256 "REPLACE_WITH_LINUX_X86_64_SHA256"
  end

  def install
    bin.install "setwall"
  end

  test do
    assert_match "setwall", shell_output("#{bin}/setwall --version")
  end
end
