import type { LibraryCoverPort } from '../../domain/library/library';

export const deviceLibraryCover: LibraryCoverPort = {
  pick() {
    return new Promise((resolve, reject) => {
      const input = document.createElement('input');
      input.type = 'file';
      input.accept = 'image/*';
      input.hidden = true;
      input.addEventListener('cancel', () => {
        input.remove();
        resolve(null);
      }, { once: true });
      input.addEventListener('change', () => {
        const file = input.files?.[0];
        input.remove();
        if (!file) {
          resolve(null);
          return;
        }
        if (!file.type.startsWith('image/')) {
          reject(new Error('Choose an image file.'));
          return;
        }
        const reader = new FileReader();
        reader.addEventListener('load', () => resolve(String(reader.result)), { once: true });
        reader.addEventListener('error', () => reject(reader.error), { once: true });
        reader.readAsDataURL(file);
      }, { once: true });
      document.body.append(input);
      try {
        input.click();
      } catch (error) {
        input.remove();
        throw error;
      }
    });
  },
};
