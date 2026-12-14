import { defineStore } from 'pinia'
import { api, type Card, type CardInput } from '../api/client'

export const useCardsStore = defineStore('cards', {
  state: () => ({
    cards: [] as Card[],
    loading: false,
  }),
  actions: {
    async fetch() {
      this.loading = true
      try {
        this.cards = await api.listCards()
      } finally {
        this.loading = false
      }
    },
    async create(card: CardInput) {
      const created = await api.createCard(card)
      this.cards.push(created)
    },
    async update(id: number, card: CardInput) {
      const updated = await api.updateCard(id, card)
      const idx = this.cards.findIndex((c) => c.id === id)
      if (idx >= 0) this.cards[idx] = updated
    },
    async remove(id: number) {
      await api.deleteCard(id)
      this.cards = this.cards.filter((c) => c.id !== id)
    },
  },
})
