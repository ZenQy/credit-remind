import { defineStore } from 'pinia'
import { api, type Channel, type ChannelInput } from '../api/client'

export const useChannelsStore = defineStore('channels', {
  state: () => ({
    channels: [] as Channel[],
    loading: false,
  }),
  actions: {
    async fetch() {
      this.loading = true
      try {
        this.channels = await api.listChannels()
      } finally {
        this.loading = false
      }
    },
    async create(ch: ChannelInput) {
      const created = await api.createChannel(ch)
      this.channels.push(created)
    },
    async update(id: number, ch: ChannelInput) {
      const updated = await api.updateChannel(id, ch)
      const idx = this.channels.findIndex((c) => c.id === id)
      if (idx >= 0) this.channels[idx] = updated
    },
    async remove(id: number) {
      await api.deleteChannel(id)
      this.channels = this.channels.filter((c) => c.id !== id)
    },
    async test(id: number) {
      await api.testChannel(id)
    },
  },
})
