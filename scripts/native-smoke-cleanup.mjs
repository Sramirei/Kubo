import { rm } from 'node:fs/promises';

// The WebDriver session may return before its process finishes shutting down.
// Do not remove app data while the driver can still leave writers behind.
export async function cleanupNativeSmoke({ driver, scratch, timeoutMs = 10_000 }) {
  if (driver.exitCode === null && driver.signalCode === null) {
    await new Promise((resolve, reject) => {
      let forceTimer;
      const finish = error => {
        clearTimeout(termTimer);
        clearTimeout(forceTimer);
        driver.off('close', closed);
        driver.off('error', failed);
        if (error) reject(error);
        else resolve();
      };
      const closed = () => finish();
      const failed = error => finish(error);
      const termTimer = setTimeout(() => {
        driver.kill('SIGKILL');
        forceTimer = setTimeout(() => finish(new Error('Native driver did not close; scratch data retained.')), 5_000);
      }, timeoutMs);
      driver.once('close', closed);
      driver.once('error', failed);
      driver.kill('SIGTERM');
    });
  }
  // WebKit descendants can finish a final write after the session is deleted.
  // Bounded retries apply only to this smoke's exclusively owned scratch tree.
  await rm(scratch, { recursive: true, force: true, maxRetries: 8, retryDelay: 100 });
}
