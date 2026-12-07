import { DataProvider } from '@h5web/app';
import { useEffect, useState, type ReactNode } from 'react';
import { Hdf5PureApi } from './Hdf5PureApi';

interface Props {
  file: File;
  engineBaseUrl: string;
  children: ReactNode;
}

export function Hdf5PureProvider({ file, engineBaseUrl, children }: Props) {
  const [api, setApi] = useState<Hdf5PureApi>();

  // An effect, so the StrictMode double mount can't leave H5Web holding a disposed worker.
  useEffect(() => {
    const instance = new Hdf5PureApi(file, engineBaseUrl);
    setApi(instance);
    return () => instance.dispose();
  }, [file, engineBaseUrl]);

  return api ? <DataProvider api={api}>{children}</DataProvider> : null;
}
