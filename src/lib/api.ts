import { invoke } from '@tauri-apps/api/core';
import type { ClipContent, ClipItem, AppSettings } from './types';

export async function searchClips(query: string, limit = 50, offset = 0): Promise<ClipItem[]> {
  return invoke('search_clips', { query, limit, offset });
}

export async function listRecent(limit = 50): Promise<ClipItem[]> {
  return invoke('list_recent', { limit });
}

export async function getClipContent(id: number): Promise<ClipContent> {
  return invoke('get_clip_content', { id });
}

export async function deleteClip(id: number): Promise<void> {
  return invoke('delete_clip', { id });
}

export async function getSettings(): Promise<AppSettings> {
  return invoke('get_settings');
}

export async function saveSettings(settings: AppSettings): Promise<void> {
  return invoke('save_settings', { settings });
}

export async function updateHotkey(hotkey: string): Promise<void> {
  return invoke('update_hotkey', { hotkey });
}

export function formatTime(ms: number): string {
  const date = new Date(ms);
  const now = new Date();
  const diffMs = now.getTime() - date.getTime();
  const diffSec = Math.floor(diffMs / 1000);

  if (diffSec < 60) return 'たった今';
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)}分前`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)}時間前`;
  return `${Math.floor(diffSec / 86400)}日前`;
}

export function appIcon(bundleId: string | null): string {
  const iconMap: Record<string, string> = {
    'com.apple.Safari': '🌐',
    'com.apple.Notes': '📝',
    'com.microsoft.VSCode': '💻',
    'com.googlecode.iterm2': '⬛',
    'com.apple.Terminal': '⬛',
    'com.tinyspeck.slackmacgap': '💬',
    'com.google.Chrome': '🌐',
  };
  if (!bundleId) return '📋';
  return iconMap[bundleId] ?? '📋';
}
