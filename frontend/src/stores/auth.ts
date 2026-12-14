import { defineStore } from 'pinia'
import { api } from '../api/client'

export const useAuthStore = defineStore('auth', {
  state: () => ({
    authenticated: false,
    checked: false,
  }),
  actions: {
    async login(password: string) {
      await api.login(password)
      this.authenticated = true
    },
    async logout() {
      await api.logout()
      this.authenticated = false
    },
    async fetchMe() {
      try {
        const { authenticated } = await api.me()
        this.authenticated = authenticated
      } catch {
        this.authenticated = false
      }
      this.checked = true
    },
    clear() {
      this.authenticated = false
    },
  },
})
