import { createContext, createElement, use, type ReactNode } from 'react'
import type { FileIconTheme, ThemeVariant } from '@fileterm/core'

export type ResolvedFileIconTheme = 'fileterm' | 'jetbrains-light' | 'jetbrains-dark'

const FileIconThemeContext = createContext<ResolvedFileIconTheme>('fileterm')
export const FileIconThemeProvider = FileIconThemeContext.Provider

const VersionControlFileIconThemeContext = createContext<ResolvedFileIconTheme | undefined>(undefined)
export const VersionControlFileIconThemeProvider = VersionControlFileIconThemeContext.Provider

export function resolveFileIconTheme(
  theme: FileIconTheme | undefined,
  variant: ThemeVariant,
  fallback: FileIconTheme = 'fileterm'
): ResolvedFileIconTheme {
  const effective = theme === 'fileterm' || theme === 'jetbrains' ? theme : fallback
  return effective === 'jetbrains' ? `jetbrains-${variant}` : 'fileterm'
}

export function useFileIconTheme(): ResolvedFileIconTheme {
  return use(FileIconThemeContext)
}

export function VersionControlFileIconScope({ children }: { children: ReactNode }) {
  const scoped = use(VersionControlFileIconThemeContext)
  const inherited = use(FileIconThemeContext)
  return createElement(FileIconThemeProvider, { value: scoped ?? inherited }, children)
}
