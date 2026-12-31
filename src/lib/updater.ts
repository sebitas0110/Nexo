export const CURRENT_VERSION = '0.2.3';
const REPO_API = 'https://api.github.com/repos/sebitas0110/Nexo/releases/latest';

export interface UpdateInfo {
  latestVersion: string;
  downloadUrl: string;
  releaseUrl: string;
}

function isNewer(latest: string, current: string): boolean {
  const a = latest.replace(/^v/, '').split('.').map(Number);
  const b = current.replace(/^v/, '').split('.').map(Number);
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    const diff = (a[i] || 0) - (b[i] || 0);
    if (diff > 0) return true;
    if (diff < 0) return false;
  }
  return false;
}

export async function checkForAppUpdate(): Promise<UpdateInfo | null> {
  try {
    const res = await fetch(REPO_API, {
      headers: { Accept: 'application/vnd.github+json' },
    });
    if (!res.ok) return null;
    const data = await res.json();
    const latestVersion: string = String(data.tag_name || '').replace(/^v/, '');
    if (!latestVersion || !isNewer(latestVersion, CURRENT_VERSION)) {
      return null;
    }

    const isAndroid = /android/i.test(navigator.userAgent);
    const assets: Array<{ name: string; browser_download_url: string }> = data.assets || [];
    const matched = assets.find((a) =>
      isAndroid ? a.name.endsWith('.apk') : a.name.endsWith('-setup.exe') || a.name.endsWith('.exe')
    );

    return {
      latestVersion,
      downloadUrl: matched?.browser_download_url || data.html_url,
      releaseUrl: data.html_url,
    };
  } catch {
    return null;
  }
}
