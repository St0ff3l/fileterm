import { createContext, use } from 'react'
import type { FileIconTheme, ThemeVariant } from '@fileterm/core'

export type ResolvedFileIconTheme = 'fileterm' | 'jetbrains-light' | 'jetbrains-dark'

const FileIconThemeContext = createContext<ResolvedFileIconTheme>('fileterm')
export const FileIconThemeProvider = FileIconThemeContext.Provider

export function resolveFileIconTheme(theme: FileIconTheme | undefined, variant: ThemeVariant): ResolvedFileIconTheme {
  return theme === 'jetbrains' ? `jetbrains-${variant}` : 'fileterm'
}

export function useFileIconTheme(): ResolvedFileIconTheme {
  return use(FileIconThemeContext)
}
