import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type Theme = 'silver' | 'obsidian'
export interface Preferences { theme: Theme; reduceMotion: boolean }
export interface Activity { id: number; at: number; message: string }
export interface Snapshot {
  preferences: Preferences
  activity: Activity[]
  databasePath: string
  logPath: string
  schemaVersion: number
  version: string
}
export type Change = { setting: 'theme'; value: Theme } | { setting: 'reduceMotion'; value: boolean }

export const readDesktop = () => invoke<Snapshot>('desktop_snapshot')
export const savePreference = (change: Change) => invoke<Snapshot>('update_preference', { change })
export const onWorkspaceChange = (listener: () => void) => listen('workspace-changed', listener)

