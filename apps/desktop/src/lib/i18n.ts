// Minimal English/Hebrew UI dictionary. Hebrew switches the Studio to RTL.
import { createContext, useContext } from "react";

const he: Record<string, string> = {
  Dashboard: "לוח בקרה", "Taskbar": "שורת המשימות", "Start menu": "תפריט התחל", Desktop: "שולחן עבודה", Dock: "דוק", "Dynamic Island": "אי דינמי",
  Widgets: "ווידג'טים", Wallpapers: "רקעים", Windows: "חלונות", Notifications: "התראות", "Quick settings": "הגדרות מהירות", "Cursor & sounds": "סמן וצלילים",
  "Context menu": "תפריט הקשר", "Theme studio": "סטודיו עיצוב", Profiles: "פרופילים", Store: "חנות", Integrations: "שילובים", "AI designer": "מעצב AI",
  "Phone updates": "עדכונים מהטלפון", Recovery: "שחזור", Performance: "ביצועים", Compatibility: "תאימות", Settings: "הגדרות", Legal: "משפטי",
  Apply: "החל", Undo: "בטל", Redo: "בצע שוב", Preview: "תצוגה מקדימה", "Restore Windows defaults": "שחזר ברירות מחדל של Windows", Save: "שמור",
  Unavailable: "לא זמין", "Safe mode": "מצב בטוח", Customize: "התאמה אישית", Search: "חיפוש", Install: "התקן", Update: "עדכן", Uninstall: "הסר",
  "Pair phone": "צמד טלפון", "Allow updates from phone": "אפשר עדכונים מהטלפון", "Check for updates": "בדוק עדכונים", "Update all": "עדכן הכל",
  "Review changes": "סקירת שינויים", Cancel: "ביטול", Close: "סגור", Language: "שפה", Revoke: "בטל הרשאה", Enabled: "מופעל",
};

export type Lang = "en" | "he";
export const LangContext = createContext<Lang>("en");
export function useT() {
  const lang = useContext(LangContext);
  return (s: string) => (lang === "he" ? he[s] ?? s : s);
}
export const dirFor = (l: Lang) => (l === "he" ? "rtl" : "ltr");
