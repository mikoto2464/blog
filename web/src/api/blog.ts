import { shallowRef } from 'vue'
import { tracked } from '../ui/progress'

interface Account { username: string; is_admin: boolean }
export interface Comment { id: number; username: string; body: string; created_at: number }
export interface FriendLink { id: number; title: string; url: string; description: string }

export const blogAccount = shallowRef<Account | null>(null)

export async function blogRequest<T>(path: string, body?: object, credentials: RequestCredentials = 'same-origin'): Promise<T> {
  const response = await tracked(() => fetch('/api/blog' + path, {
    credentials,
    headers: body ? { 'Content-Type': 'application/json' } : undefined,
    method: body ? 'POST' : 'GET',
    body: body ? JSON.stringify(body) : undefined,
  }))
  if (!response.ok) {
    const error = await response.json().catch(() => null)
    if (response.status === 401 && credentials !== 'omit') blogAccount.value = null
    throw new Error(error?.message ?? '请求失败，请稍后重试')
  }
  if (response.status === 204 || (response.status === 201 && !response.headers.get('Content-Type')?.includes('application/json'))) return undefined as T
  return response.json()
}

export function returnToBlog(value: unknown) {
  if (typeof value !== 'string') return '/'
  try {
    const url = new URL(value, window.location.origin)
    return url.origin === window.location.origin && ['/', '/links', '/guestbook', '/manage'].includes(url.pathname)
      ? url.pathname + url.search : '/'
  } catch { return '/' }
}
