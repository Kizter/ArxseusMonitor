import { useCallback, useEffect, useRef, useState } from "react";

export type AsyncState<T> = {
  data: T | null;
  loading: boolean;
  error: string | null;
  reload: () => void;
};

/**
 * Muat data sekali saat dipasang (dan lagi lewat `reload`). Hasil lama tetap
 * tampil selama memuat ulang, dan hasil dari pemanggilan yang sudah usang
 * dibuang supaya klik berturut-turut tidak saling menimpa.
 */
export function useAsync<T>(load: () => Promise<T>): AsyncState<T> {
  const [data, setData] = useState<T | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const ticket = useRef(0);
  const loader = useRef(load);
  loader.current = load;

  const run = useCallback(() => {
    const mine = ++ticket.current;
    setLoading(true);
    setError(null);

    loader
      .current()
      .then((result) => {
        if (mine !== ticket.current) return;
        setData(result);
      })
      .catch((reason: unknown) => {
        if (mine !== ticket.current) return;
        setError(String(reason));
      })
      .finally(() => {
        if (mine === ticket.current) setLoading(false);
      });
  }, []);

  useEffect(() => {
    run();
    return () => {
      ticket.current += 1;
    };
  }, [run]);

  return { data, loading, error, reload: run };
}

/** `true` selama komponen terpasang; dipakai agar hasil async tidak menimpa state setelah dilepas. */
export function useMounted(): { current: boolean } {
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  return mounted;
}
