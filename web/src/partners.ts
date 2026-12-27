/** People of a shop are often written with its name in front, which the list already shows. */
export function bare(shop: string, name: string) {
  const full = name.trim()
  return (shop && full.startsWith(shop) && full.slice(shop.length).replace(/^[\s·—-]+/, '')) || full
}

/** The people in a pasted message such as “慕野名单：慕野慧慧 慕野小野”, each once. */
export function peopleIn(shop: string, text: string) {
  const parts = text.replace(/\S*[:：]/g, ' ').split(/[\s,，、;；|/]+/).map((x) => x.replace(/^\d+[.)）]?/, ''))
  return [...new Set(parts.filter((x) => x && x !== shop).map((x) => bare(shop, x).slice(0, 30)))]
}
