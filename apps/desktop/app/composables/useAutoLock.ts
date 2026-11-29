import { ref, onMounted, onUnmounted, watch } from 'vue';
import { useVaultStore } from '../stores/vaultStore.js';
import { useDialogStore } from '../stores/dialogStore.js';
import { safeSetItem, safeGetItem } from '../utils/safeStorage';

const timeoutMinutes = ref(15);
const remainingSeconds = ref(0)
const lastActivity = ref(Date.now())
let timer: ReturnType<typeof setInterval> | null = null

const EVENTS = ['mousemove', 'mousedown', 'keydown', 'touchstart', 'wheel']

export const useAutoLock = () => {
  // Asumsi auto-import Nuxt (vaultStore, dialogStore)
  const vaultStore = useVaultStore()
  const dialogStore = useDialogStore()

  const ping = () => { lastActivity.value = Date.now() }

  const start = () => {
    stop()
    EVENTS.forEach(e => window.addEventListener(e, ping, { passive: true }))
    timer = setInterval(() => {
      if (timeoutMinutes.value <= 0 || !vaultStore.isUnlocked) return
      
      const idle = Date.now() - lastActivity.value
      const maxIdle = timeoutMinutes.value * 60 * 1000
      remainingSeconds.value = Math.max(0, Math.floor((maxIdle - idle) / 1000))

      if (idle > maxIdle) {
        stop()
        void (async () => {
          try {
            await vaultStore.persist(false)
          } catch {}
          await vaultStore.lock()
          dialogStore.showToast('Proteksi Data dikunci otomatis karena tidak ada aktivitas', 'info', 3000)
        })()
      }
    }, 1000)
  }

  const stop = () => {
    EVENTS.forEach(e => window.removeEventListener(e, ping))
    if (timer) {
      clearInterval(timer)
      timer = null
    }
  }

  const setTimeoutMinutes = (m: number) => {
    timeoutMinutes.value = m
    safeSetItem('boba_auto_lock_timeout', m.toString())
    ping()
  }

  onMounted(() => {
    const saved = safeGetItem('boba_auto_lock_timeout')
    if (saved !== null) {
      const parsed = parseInt(saved, 10)
      if (!Number.isNaN(parsed) && parsed >= 0) {
        timeoutMinutes.value = parsed
      }
    }

    watch([() => vaultStore.isUnlocked, timeoutMinutes], ([unlocked, minutes]) => {
      if (unlocked && minutes > 0) {
        ping()
        start()
      } else {
        stop()
      }
    }, { immediate: true })
  })

  onUnmounted(stop)

  return { timeoutMinutes, remainingSeconds, setTimeoutMinutes }
}
