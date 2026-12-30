// The installer, npm packages and the Rust compiler refer to the same six files.
export const PLATFORMS = [
  { name: 'macos-arm64', os: 'darwin', cpu: 'arm64', triple: 'aarch64-apple-darwin', label: 'macOS, Apple silicon' },
  { name: 'macos-x64', os: 'darwin', cpu: 'x64', triple: 'x86_64-apple-darwin', label: 'macOS, Intel' },
  { name: 'linux-x64', os: 'linux', cpu: 'x64', libc: 'glibc', triple: 'x86_64-unknown-linux-gnu', label: 'Linux x86-64, glibc' },
  { name: 'linux-arm64', os: 'linux', cpu: 'arm64', libc: 'glibc', triple: 'aarch64-unknown-linux-gnu', label: 'Linux ARM64, glibc' },
  { name: 'linux-x64-musl', os: 'linux', cpu: 'x64', libc: 'musl', triple: 'x86_64-unknown-linux-musl', label: 'Linux x86-64, musl (Alpine)' },
  { name: 'windows-x64', os: 'win32', cpu: 'x64', exe: true, triple: 'x86_64-pc-windows-msvc', label: 'Windows x64' },
];

export const fileName = (target) => `postext-${target.name}${target.exe ? '.exe' : ''}`;
