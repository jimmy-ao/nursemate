import { Navigate, Route, Routes } from 'react-router'
import { languages } from './content'
import { Page } from './page'

/** The language is part of each URL, so the App Store listing can link to either one. */
export function App() {
  return (
    <Routes>
      {languages.map((language) => (
        <Route key={language} path={language}>
          <Route index element={<Page language={language} name="home" />} />
          <Route
            path="support"
            element={<Page language={language} name="support" />}
          />
          <Route
            path="privacy"
            element={<Page language={language} name="privacy" />}
          />
          <Route
            path="*"
            element={<Page language={language} name="notFound" />}
          />
        </Route>
      ))}
      <Route path="support" element={<Navigate to="/fr/support" replace />} />
      <Route path="privacy" element={<Navigate to="/fr/privacy" replace />} />
      <Route path="/" element={<Navigate to="/fr" replace />} />
      <Route path="*" element={<Page language="fr" name="notFound" />} />
    </Routes>
  )
}
