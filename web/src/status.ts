import { ref } from 'vue'

/** Summary text published by the active view for the bottom status bar. */
export const pageStatus = ref('')

export function setPageStatus(text: string) {
  pageStatus.value = text
}
