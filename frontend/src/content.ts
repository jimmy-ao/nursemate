export const languages = ['fr', 'en'] as const
export type Language = (typeof languages)[number]
export type PageName = 'home' | 'support' | 'privacy' | 'notFound'

interface PageContent {
  title: string
  intro: string
  sections: { title: string; body: string }[]
}

interface SiteContent {
  languageName: string
  skip: string
  navigation: string
  notice: string
  pages: Record<PageName, PageContent>
}

/**
 * Draft text for the build phase. The privacy policy needs legal review, a data
 * controller and contact details before release.
 */
export const content: Record<Language, SiteContent> = {
  fr: {
    languageName: 'Français',
    skip: 'Aller au contenu',
    navigation: 'Navigation principale',
    notice:
      'Version de démonstration : n’y saisissez aucune donnée réelle de patient.',
    pages: {
      home: {
        title: 'Vos soins à domicile, bien organisés',
        intro:
          'NurseMate est une application en cours de développement pour les infirmières et infirmiers libéraux, seuls ou en cabinet.',
        sections: [],
      },
      support: {
        title: 'Assistance',
        intro: 'L’application est en cours de développement.',
        sections: [
          {
            title: 'Je n’arrive pas à me connecter',
            body: 'Vérifiez votre adresse e-mail et votre mot de passe. Après cinq échecs, attendez quinze minutes avant de réessayer.',
          },
          {
            title: 'Nous contacter',
            body: 'Les coordonnées de l’assistance seront publiées ici avant la sortie de l’application.',
          },
        ],
      },
      privacy: {
        title: 'Confidentialité',
        intro:
          'Projet de politique de confidentialité pour la version de démonstration. La politique définitive sera publiée avant la sortie de l’application.',
        sections: [
          {
            title: 'Données utilisées',
            body: 'La version de démonstration ne contient que des données fictives : profils d’infirmiers, cabinets et journal des accès.',
          },
          {
            title: 'Publicité et suivi',
            body: 'Nous n’utilisons ni publicité, ni outil de suivi, et nous ne vendons aucune donnée.',
          },
          {
            title: 'Ce site',
            body: 'Ce site ne dépose aucun cookie et n’utilise aucun outil de mesure d’audience.',
          },
        ],
      },
      notFound: {
        title: 'Page introuvable',
        intro: 'Cette page n’existe pas ou a été déplacée.',
        sections: [],
      },
    },
  },
  en: {
    languageName: 'English',
    skip: 'Skip to content',
    navigation: 'Main navigation',
    notice: 'Demo version: do not enter any real patient data.',
    pages: {
      home: {
        title: 'Home care visits, well organised',
        intro:
          'NurseMate is an app in development for self-employed nurses, working alone or in a practice.',
        sections: [],
      },
      support: {
        title: 'Support',
        intro: 'The app is in development.',
        sections: [
          {
            title: 'I can’t sign in',
            body: 'Check your email and password. After five failed attempts, wait fifteen minutes before trying again.',
          },
          {
            title: 'Contact us',
            body: 'Support contact details will be published here before the app is released.',
          },
        ],
      },
      privacy: {
        title: 'Privacy',
        intro:
          'Draft privacy policy for the demo version. The final policy will be published before the app is released.',
        sections: [
          {
            title: 'Data we use',
            body: 'The demo version holds only made-up data: nurse profiles, practices and an access log.',
          },
          {
            title: 'Advertising and tracking',
            body: 'We use no advertising and no tracking tools, and we never sell data.',
          },
          {
            title: 'This website',
            body: 'This website sets no cookies and uses no analytics.',
          },
        ],
      },
      notFound: {
        title: 'Page not found',
        intro: 'This page does not exist or has moved.',
        sections: [],
      },
    },
  },
}
