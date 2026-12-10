class Kanko < Formula
  desc "Human Attention Protocol (Shisa Kanko) for Git commits"
  homepage "https://github.com/AfonsoPaiva/kanko"
  url "https://github.com/AfonsoPaiva/kanko/archive/refs/tags/v0.2.0.tar.gz"
  sha256 "REPLACE_WITH: curl -sL <url> | shasum -a 256"
  license "MIT"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/kanko --version")
  end
end
