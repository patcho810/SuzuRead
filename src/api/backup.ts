import { invoke } from "@tauri-apps/api/core";
import type { BookRecord } from "./books";
export const backupBook = (bookId: string) => invoke<boolean>("backup_book", { bookId });
export const restoreBookBackup = () => invoke<BookRecord | null>("restore_book_backup");
